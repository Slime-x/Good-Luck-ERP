use super::*;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierManualReplacement {
    pub payment_id: Uuid,
    pub allocations: Vec<AllocationInput>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierAllocationChange {
    pub source: Source,
    pub before: Vec<Allocation>,
    pub after: Vec<Allocation>,
    #[serde(skip)]
    event_revision: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierReplay {
    pub before: SupplierBalance,
    pub after: SupplierBalance,
    pub changed_manual_payments: Vec<Uuid>,
    pub allocation_changes: Vec<SupplierAllocationChange>,
}

pub(in crate::db) fn opening(
    db: &Connection,
    revision: i64,
    supplier: Uuid,
    prior: i64,
    corrected_amount: Money,
    manual: &[SupplierManualReplacement],
) -> Result<SupplierReplay> {
    let mut activities = Vec::new();
    let at = revision - 1;
    let (baseline, _) = load_account(db, supplier, at, None, None, Some(&mut activities))?;
    let before = baseline.summary()?;
    let corrected = activities
        .iter_mut()
        .find(|activity| activity.revision == prior)
        .ok_or(Error::EventUnavailable)?;
    if !matches!(corrected.kind, SupplierActivityKind::Opening) {
        return Err(Error::EventUnavailable);
    }
    corrected.amount = corrected_amount;
    corrected.revision = revision;
    corrected.source.posting.revision = revision.to_string();
    corrected.source.event_revision = revision.to_string();
    let replay = reconcile(db, before, revision, activities, None, manual)?;
    if replay.after.actual_cash_paid != replay.before.actual_cash_paid {
        return Err(Error::Storage);
    }
    Ok(replay)
}

pub(in crate::db) fn historical(
    db: &Connection,
    revision: i64,
    prior: i64,
    supplier: Uuid,
    transaction: &SupplierMaterialRecord,
    manual: &[SupplierManualReplacement],
) -> Result<SupplierReplay> {
    let mut activities = Vec::new();
    let (baseline, _) = load_account(
        db,
        supplier,
        revision - 1,
        None,
        None,
        Some(&mut activities),
    )?;
    let position = activities
        .iter()
        .position(|activity| activity.revision == prior)
        .ok_or(Error::EventUnavailable)?;
    let mut changed = activities.remove(position);
    if transaction.action != "void" {
        changed.revision = revision;
        changed.source = transaction.source.clone();
        changed.amount = transaction.amount.ok_or(Error::Storage)?;
        activities.push(changed);
        activities.sort_by(|left, right| {
            (&left.source.business_date, left.sequence)
                .cmp(&(&right.source.business_date, right.sequence))
        });
    }
    let mut replay = reconcile(
        db,
        baseline.summary()?,
        revision,
        activities,
        Some(prior),
        manual,
    )?;
    if transaction.action == "void"
        && transaction.kind == Kind::Payment
        && transaction.allocation_mode.as_deref() == Some("manual")
    {
        replay
            .changed_manual_payments
            .push(transaction.source.posting.event_id);
    }
    Ok(replay)
}

fn reconcile(
    db: &Connection,
    before: SupplierBalance,
    revision: i64,
    activities: Vec<EffectiveActivity>,
    replaced_financial_event: Option<i64>,
    manual: &[SupplierManualReplacement],
) -> Result<SupplierReplay> {
    let at = revision - 1;
    let mut replacements = BTreeMap::new();
    for replacement in manual {
        if replacements
            .insert(replacement.payment_id, &replacement.allocations)
            .is_some()
        {
            return Err(Error::InvalidInput(
                "Enter one replacement allocation per supplier payment.",
            ));
        }
    }
    let mut account = Account {
        supplier: before.supplier_id,
        at: revision,
        obligations: Vec::new(),
        payments: BTreeMap::new(),
    };
    let mut changed_manual_payments = Vec::new();
    let mut allocation_changes = Vec::new();
    for activity in activities {
        let EffectiveActivity {
            revision: activity_revision,
            source,
            kind,
            amount,
            ..
        } = activity;
        let id = source.posting.event_id;
        let changes_event = activity_revision == revision && replaced_financial_event.is_some();
        let original_revision = if changes_event {
            replaced_financial_event.ok_or(Error::Storage)?
        } else {
            activity_revision
        };
        match kind {
            SupplierActivityKind::Opening | SupplierActivityKind::Purchase => {
                account.obligations.push(Obligation {
                    source,
                    opening: matches!(kind, SupplierActivityKind::Opening),
                    amount,
                    outstanding: amount,
                    revision: activity_revision,
                });
            }
            SupplierActivityKind::Payment | SupplierActivityKind::AdvanceApplication => {
                let before = records::effective_allocations(db, original_revision, at)?;
                let transaction = db.query_row(
                    "SELECT json_extract(request, '$.draft') FROM supplier_material_writes WHERE revision = ?1",
                    [activity_revision],
                    |row| row.get::<_, String>(0),
                )?;
                let transaction: SupplierMaterialDraft = serde_json::from_str(&transaction)?;
                let after = match transaction.change.replacement() {
                    Some(Transaction::Payment { allocation, .. }) => {
                        let result = match allocation {
                            AllocationMode::Fifo => {
                                account.payment(id, activity_revision, amount, allocation)?
                            }
                            AllocationMode::Manual { .. } => {
                                let allocations = replacements.remove(&id).map_or_else(
                                    || {
                                        before
                                            .iter()
                                            .map(|a| AllocationInput {
                                                obligation_id: a.obligation_id,
                                                amount: a.amount,
                                            })
                                            .collect()
                                    },
                                    |lines| lines.to_vec(),
                                );
                                let proposed = AllocationMode::Manual { allocations };
                                let reviewed = account.payment(id, activity_revision, amount, &proposed).map_err(|_| {
                                    Error::SupplierDependency(
                                        "A manual supplier payment needs reviewed replacement allocations.",
                                    )
                                })?;
                                if instructions(&before) != instructions(&reviewed) {
                                    changed_manual_payments.push(id);
                                }
                                reviewed
                            }
                        };
                        account.payments.insert(
                            activity_revision,
                            Advance {
                                source: source.clone(),
                                cash_paid: amount,
                                remaining: amount,
                                revision: activity_revision,
                            },
                        );
                        result
                    }
                    Some(Transaction::AdvanceApplication {
                        payment_id,
                        purchase_id,
                        ..
                    }) => {
                        vec![account.apply_advance(*payment_id, *purchase_id, amount).map_err(|_| {
                            Error::SupplierDependency(
                                "The named supplier payment or purchase can no longer support its advance application. Review those references.",
                            )
                        })?]
                    }
                    _ => return Err(Error::InvalidSnapshot),
                };
                for line in &after {
                    let payment = account
                        .payments
                        .get_mut(&line.payment_revision)
                        .ok_or(Error::Storage)?;
                    let target = account
                        .obligations
                        .iter_mut()
                        .find(|row| row.revision == line.obligation_revision)
                        .ok_or(Error::Storage)?;
                    payment.remaining =
                        payment.remaining.checked_sub(line.amount)?.nonnegative()?;
                    target.outstanding =
                        target.outstanding.checked_sub(line.amount)?.nonnegative()?;
                }
                if after != before || (changes_event && !after.is_empty()) {
                    allocation_changes.push(SupplierAllocationChange {
                        source,
                        before,
                        after,
                        event_revision: activity_revision,
                    });
                }
            }
        }
    }
    if !replacements.is_empty() {
        return Err(Error::InvalidInput(
            "Choose an effective manual payment for this supplier.",
        ));
    }
    let after = account.summary()?;
    Ok(SupplierReplay {
        before,
        after,
        changed_manual_payments,
        allocation_changes,
    })
}

fn instructions(allocations: &[Allocation]) -> BTreeMap<Uuid, Money> {
    allocations
        .iter()
        .map(|line| (line.obligation_id, line.amount))
        .collect()
}

pub(in crate::db) fn save(
    db: &Connection,
    revision: i64,
    supplier: Uuid,
    replay: &SupplierReplay,
) -> Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO supplier_allocation_replay VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for change in &replay.allocation_changes {
        db.execute(
            "INSERT INTO supplier_allocation_versions VALUES (?1, ?2, ?3)",
            params![revision, change.event_revision, supplier.to_string()],
        )?;
        for (position, line) in change.after.iter().enumerate() {
            insert.execute(params![
                revision,
                change.event_revision,
                i64::try_from(position).map_err(|_| Error::Overflow)?,
                supplier.to_string(),
                line.payment_revision,
                line.opening.then_some(line.obligation_revision),
                (!line.opening).then_some(line.obligation_revision),
                line.amount.paisa(),
            ])?;
        }
    }
    Ok(())
}

pub(in crate::db) fn verify(db: &Connection, revision: i64, replay: &SupplierReplay) -> Result<()> {
    let mut statement = db.prepare(
        "SELECT event_revision FROM supplier_allocation_versions WHERE revision = ?1 ORDER BY event_revision",
    )?;
    let actual = statement
        .query_map([revision], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    let expected: BTreeSet<_> = replay
        .allocation_changes
        .iter()
        .map(|change| change.event_revision)
        .collect();
    if actual != expected {
        return Err(Error::InvalidSnapshot);
    }
    for change in &replay.allocation_changes {
        if records::effective_allocations(db, change.event_revision, revision)? != change.after {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}
