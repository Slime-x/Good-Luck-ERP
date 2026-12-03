use std::sync::{Arc, Barrier};

use base64::{Engine, engine::general_purpose::STANDARD};
use good_luck_footwear_erp::{
    Error,
    db::{
        Database,
        master::{MasterAction, MasterData, MasterKind, MasterList, MasterRecord, MasterWrite},
    },
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

fn fresh() -> (TempDir, Database) {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    (dir, db)
}

fn request(operation: Value) -> MasterWrite {
    serde_json::from_value(json!({ "requestId": Uuid::new_v4(), "change": operation })).unwrap()
}

fn create(db: &Database, data: Value) -> MasterRecord {
    db.write_master(&request(json!({ "operation": "create", "data": data })))
        .unwrap()
}

fn update(db: &Database, row: &MasterRecord, data: Value) -> MasterRecord {
    db.write_master(&request(json!({
        "operation": "update", "id": row.id, "expectedRevision": row.revision, "data": data
    })))
    .unwrap()
}

fn archive(db: &Database, row: &MasterRecord) -> MasterRecord {
    db.write_master(&request(json!({
        "operation": "archive", "id": row.id, "expectedRevision": row.revision
    })))
    .unwrap()
}

fn list(db: &Database, kind: MasterKind, parent_id: Option<Uuid>) -> Vec<MasterRecord> {
    db.list_master(MasterList {
        kind,
        parent_id,
        include_archived: false,
    })
    .unwrap()
}

fn article(number: &str) -> Value {
    json!({
        "kind": "article", "articleNumber": number, "sizeRange": "39–43",
        "productionCost": "92233720368547758.07", "sellingPrice": "123.40"
    })
}

fn png(width: u32, pixel: u8) -> String {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, 1);
    encoder
        .add_text_chunk("Comment".into(), "Synthetic metadata".into())
        .unwrap();
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![pixel; width as usize])
        .unwrap();
    writer.finish().unwrap();
    STANDARD.encode(bytes)
}

#[test]
fn ac04_articles_colours_and_materials_use_exact_defaults_and_fixed_cartons() {
    let (dir, db) = fresh();
    let cartons = list(&db, MasterKind::Material, None);
    assert_eq!(cartons.len(), 2);
    assert!(cartons.iter().all(|record| record.revision == "0"));
    assert_ne!(cartons[0].id, cartons[1].id);

    let boxed = create(&db, article(" 00557 "));
    let mut loose_input = article("B-80");
    loose_input["packingMode"] = json!("loose");
    let loose = create(&db, loose_input);
    for (row, mode, capacity) in [(boxed.clone(), "boxed", 20), (loose.clone(), "loose", 30)] {
        let record = serde_json::to_value(&row).unwrap();
        assert_eq!(record["packingMode"], mode);
        assert_eq!(record["packing"]["pairsPerCarton"], capacity);
        assert_eq!(record["productionCost"], "92233720368547758.07");
        let sku = db
            .read_master(row.packing.unwrap().carton_material_id)
            .unwrap();
        assert_eq!(serde_json::to_value(sku).unwrap()["cartonMode"], mode);
    }
    let mut changed = article("00557");
    changed["packingMode"] = json!("loose");
    assert!(matches!(db.write_master(&request(json!({
        "operation": "update", "id": boxed.id, "expectedRevision": boxed.revision, "data": changed
    }))), Err(Error::InvalidInput(_))));
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "create", "data": article("b-80")
        }))),
        Err(Error::MasterDuplicate(_))
    ));
    let updated = update(&db, &loose, article("B-80"));
    assert_eq!(updated.packing, loose.packing);

    let black = create(
        &db,
        json!({
            "kind": "colour", "articleId": boxed.id, "name": "Black", "productionCost": "0.01"
        }),
    );
    let white = create(
        &db,
        json!({
            "kind": "colour", "articleId": boxed.id, "name": "White"
        }),
    );
    assert!(matches!(
        &white.data,
        MasterData::Colour {
            production_cost: None,
            ..
        }
    ));
    assert_eq!(
        serde_json::to_value(&black).unwrap()["productionCost"],
        "0.01"
    );
    assert_eq!(list(&db, MasterKind::Colour, Some(boxed.id)).len(), 2);
    assert!(archive(&db, &boxed).archived);
    assert!(list(&db, MasterKind::Colour, Some(boxed.id)).is_empty());
    assert_eq!(
        db.list_master(MasterList {
            kind: MasterKind::Colour,
            include_archived: true,
            parent_id: Some(boxed.id)
        })
        .unwrap()
        .len(),
        2
    );
    assert_eq!(db.read_master(black.id).unwrap(), black);
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "create", "data": {"kind": "colour", "articleId": boxed.id, "name": "Red"}
        }))),
        Err(Error::MasterUnavailable)
    ));
    assert!(archive(&db, &white).archived);

    let unit = create(&db, json!({"kind": "unit", "name": "linear metre"}));
    let material = create(
        &db,
        json!({
            "kind": "material", "name": "Synthetic fabric", "unitId": unit.id, "minimumStock": "0.123456"
        }),
    );
    assert_eq!(
        serde_json::to_value(&material).unwrap()["minimumStock"],
        "0.123456"
    );
    assert!(serde_json::from_value::<MasterData>(json!({
        "kind": "material", "name": "Synthetic fabric", "unitId": unit.id, "minimumStock": "0.1234567"
    })).is_err());
    assert!(matches!(db.write_master(&request(json!({
        "operation": "create", "data": {
            "kind": "material", "name": "Synthetic fabric", "unitId": unit.id, "minimumStock": "-0.000001"
        }
    }))), Err(Error::InvalidInput(_))));
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "archive", "id": cartons[0].id, "expectedRevision": "0"
        }))),
        Err(Error::InvalidInput(_))
    ));

    drop(db);
    let reopened = Database::open(dir.path()).unwrap();
    assert_eq!(reopened.read_master(material.id).unwrap(), material);
    assert_eq!(reopened.master_history(boxed.id).unwrap()[1].record, boxed);
    assert_eq!(
        reopened.master_history(loose.id).unwrap()[0]
            .previous
            .as_ref(),
        Some(&loose)
    );
}

#[test]
fn ac04_customers_reuse_locations_and_keep_branches_phones_and_prices() {
    let (_dir, db) = fresh();
    let location = create(
        &db,
        json!({"kind": "location", "name": "  Test\u{a0}   Junction "}),
    );
    assert_eq!(
        serde_json::to_value(&location).unwrap()["region"],
        "notGiven"
    );
    let invalid = request(json!({
        "operation": "create", "data": {"kind": "location", "name": "test\tJUNCTION", "region": "east"}
    }));
    assert!(matches!(
        db.write_master(&invalid),
        Err(Error::MasterDuplicate(_))
    ));

    let party = |pan: &str| {
        json!({
            "kind": "customer", "name": "Fictional Shoes", "collectionLocationId": location.id, "pan": pan
        })
    };
    let customer = create(&db, party("000000001"));
    assert_eq!(serde_json::to_value(&customer).unwrap()["pan"], "000000001");
    for pan in ["", "00000001", "00000000x", "००००००००१", "000000002 "] {
        assert!(matches!(
            db.write_master(&request(json!({
                "operation": "create", "data": party(pan)
            }))),
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "create", "data": party("000000001")
        }))),
        Err(Error::MasterDuplicate(_))
    ));
    let other = create(&db, party("000000002"));
    for name in ["Shop A", "Shop B"] {
        create(
            &db,
            json!({
                "kind": "branch", "customerId": customer.id, "locationId": location.id,
                "name": name, "address": "Synthetic address"
            }),
        );
    }
    let phones = ["00100", "+000 0100"];
    assert!(list(&db, MasterKind::Phone, Some(customer.id)).is_empty());
    for phone in phones {
        create(
            &db,
            json!({"kind": "phone", "customerId": customer.id, "phone": phone}),
        );
    }
    assert_eq!(list(&db, MasterKind::Phone, Some(customer.id)).len(), 2);
    let branches = list(&db, MasterKind::Branch, Some(customer.id));
    assert_eq!(branches.len(), 2);
    assert!(matches!(db.write_master(&request(json!({
        "operation": "update", "id": branches[0].id, "expectedRevision": branches[0].revision,
        "data": {"kind": "branch", "customerId": other.id, "locationId": location.id, "name": "Moved"}
    }))), Err(Error::InvalidInput(_))));

    let supplier = create(
        &db,
        json!({
            "kind": "supplier", "name": "Sample Supplies", "supplierType": "miscellaneous"
        }),
    );
    assert_eq!(serde_json::to_value(&supplier).unwrap()["pan"], Value::Null);
    let supplier = update(
        &db,
        &supplier,
        json!({
            "kind": "supplier", "name": "Sample Supplies", "supplierType": "individual",
            "locationId": location.id, "phone": "000001"
        }),
    );
    let east = update(
        &db,
        &location,
        json!({
            "kind": "location", "name": "Test Junction", "region": "east"
        }),
    );
    assert_eq!(
        serde_json::to_value(db.read_master(location.id).unwrap()).unwrap()["region"],
        "east"
    );
    let east = update(
        &db,
        &east,
        json!({"kind": "location", "name": "Test Junction Renamed"}),
    );
    assert_eq!(serde_json::to_value(&east).unwrap()["region"], "east");
    assert_eq!(db.read_master(customer.id).unwrap(), customer);
    assert_eq!(list(&db, MasterKind::Branch, Some(customer.id)), branches);
    assert!(archive(&db, &east).archived);
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "create", "data": party("000000003")
        }))),
        Err(Error::MasterUnavailable)
    ));
    assert!(archive(&db, &supplier).archived);
    assert!(list(&db, MasterKind::Supplier, None).is_empty());

    let product = create(&db, article("T-01"));
    let price_data = json!({
        "kind": "customerPrice", "customerId": customer.id, "articleId": product.id, "sellingPrice": "20.03"
    });
    let price = create(&db, price_data.clone());
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "create", "data": price_data
        }))),
        Err(Error::MasterDuplicate(_))
    ));
    let mut next = price_data.clone();
    next["sellingPrice"] = json!("17.05");
    let price = update(&db, &price, next);
    assert!(archive(&db, &price).archived);
    let replacement = create(&db, price_data);
    assert_ne!(replacement.id, price.id);
    assert_eq!(db.master_history(price.id).unwrap().len(), 3);
    assert_eq!(
        serde_json::to_value(&replacement).unwrap()["sellingPrice"],
        "20.03"
    );
    assert_eq!(
        list(&db, MasterKind::CustomerPrice, Some(customer.id)),
        vec![replacement]
    );
    assert!(archive(&db, &customer).archived);
    assert!(list(&db, MasterKind::Branch, Some(customer.id)).is_empty());
}

#[test]
fn ac03_ac15_photos_strip_metadata_replay_rollback_and_restore_atomically() {
    let (dir, db) = fresh();
    let input = request(json!({
        "operation": "create", "data": article("I-42"), "photo": { "operation": "replace", "pngBase64": png(1, 7) }
    }));
    let product = db.write_master(&input).unwrap();
    let photo = product.photo_id.unwrap();
    let original = db.read_photograph(photo).unwrap();
    let mut decoder = png::Decoder::new(std::io::Cursor::new(
        STANDARD.decode(&original.png_base64).unwrap(),
    ))
    .read_info()
    .unwrap();
    let mut pixel = [0];
    decoder.next_frame(&mut pixel).unwrap();
    decoder.finish().unwrap();
    assert_eq!(pixel, [7]);
    assert!(decoder.info().uncompressed_latin1_text.is_empty());

    let colour = db.write_master(&request(json!({
        "operation": "create", "data": {"kind": "colour", "articleId": product.id, "name": "Blue"},
        "photo": {"operation": "replace", "pngBase64": png(1, 7)}
    }))).unwrap();
    assert_eq!(colour.photo_id, Some(photo));

    let conn = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    for bad in ["dW5zYWZl".to_owned(), png(4097, 7)] {
        assert!(matches!(db.write_master(&request(json!({
            "operation": "create", "data": article("invalid image"), "photo": { "operation": "replace", "pngBase64": bad }
        }))), Err(Error::InvalidInput(_))));
    }
    assert!(matches!(db.write_master(&request(json!({
        "operation": "create", "data": article("I-42"), "photo": {"operation": "replace", "pngBase64": png(1, 9)}
    }))), Err(Error::MasterDuplicate(_))));
    assert_eq!(
        conn.query_row("SELECT count(*) FROM master_photos", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(db.status().unwrap().data_revision, "2");

    conn.execute_batch(
        "CREATE TRIGGER fixture_reject_master_audit BEFORE INSERT ON audit_log
         WHEN NEW.action = 'master_update'
         BEGIN SELECT RAISE(ABORT, 'synthetic audit failure'); END;",
    )
    .unwrap();
    assert!(matches!(db.write_master(&request(json!({
        "operation": "update", "id": product.id, "expectedRevision": product.revision,
        "data": article("I-42 edited"), "photo": {"operation": "replace", "pngBase64": png(1, 13)}
    }))), Err(Error::Sql(_))));
    conn.execute_batch("DROP TRIGGER fixture_reject_master_audit;")
        .unwrap();
    assert_eq!(db.read_master(product.id).unwrap(), product);
    assert_eq!(db.status().unwrap().data_revision, "2");
    assert_eq!(
        conn.query_row("SELECT count(*) FROM master_photos", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );

    let snapshot = db.create_snapshot().unwrap();
    let updated = db
        .write_master(&request(json!({
            "operation": "update", "id": product.id, "expectedRevision": product.revision,
            "data": article("I-42"), "photo": {"operation": "replace", "pngBase64": png(1, 11)}
        })))
        .unwrap();
    let removed = db
        .write_master(&request(json!({
            "operation": "update", "id": product.id, "expectedRevision": updated.revision,
            "data": article("I-42"), "photo": {"operation": "remove"}
        })))
        .unwrap();
    assert!(removed.photo_id.is_none());
    let new_photo = updated.photo_id.unwrap();
    assert_ne!(new_photo, photo);
    assert_eq!(db.write_master(&input).unwrap(), product);
    assert_eq!(
        db.read_photograph(photo).unwrap().png_base64,
        original.png_base64
    );
    let changes = db.master_history(product.id).unwrap();
    assert_eq!(changes[0].action, MasterAction::Update);
    assert_eq!(changes[0].previous.as_ref(), Some(&updated));
    assert!(matches!(
        db.write_master(&request(json!({
            "operation": "archive", "id": product.id, "expectedRevision": product.revision
        }))),
        Err(Error::StaleRevision)
    ));

    let recovery = db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(recovery.data_revision, removed.revision);
    assert!(matches!(
        db.read_photograph(new_photo),
        Err(Error::MasterUnavailable)
    ));
    drop(db);
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.read_master(product.id).unwrap(), product);
    assert_eq!(
        db.read_photograph(photo).unwrap().png_base64,
        original.png_base64
    );
}

#[test]
fn ac03_retried_master_write_commits_once_and_shares_fingerprint_namespace() {
    let (_dir, db) = fresh();
    let db = Arc::new(db);
    let input = Arc::new(request(
        json!({"operation": "create", "data": article("Synthetic")}),
    ));
    let barrier = Arc::new(Barrier::new(5));
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let (db, input, barrier) = (db.clone(), input.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                db.write_master(&input).unwrap()
            })
        })
        .collect();
    barrier.wait();
    let records: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert!(records.iter().all(|record| record == &records[0]));
    assert_eq!(db.status().unwrap().data_revision, "1");
    assert!(matches!(
        db.change_fiscal_policy(input.request_id, 1, 5, 1),
        Err(Error::RequestConflict)
    ));
}

#[test]
fn ac01_sql_constraints_reject_wrong_references_and_mutating_fixed_values() {
    let (dir, db) = fresh();
    let product = create(&db, article("F-09"));
    let article_id = product.id.to_string();
    let conn = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON;")
        .unwrap();
    for sql in [
        "UPDATE articles SET packing_mode = 'loose' WHERE id = ?1",
        "UPDATE articles SET carton_material_id = (SELECT id FROM materials WHERE carton_mode = 'loose') WHERE id = ?1",
        "UPDATE articles SET production_cost_paisa = -1 WHERE id = ?1",
        "UPDATE articles SET photo_id = 'missing' WHERE id = ?1",
        "DELETE FROM articles WHERE id = ?1",
        "DELETE FROM master_entities WHERE id = ?1",
        "DELETE FROM audit_log WHERE master_id = ?1",
        "UPDATE master_entities SET revision = 999 WHERE id = ?1",
    ] {
        assert!(conn.execute(sql, params![article_id]).is_err(), "{sql}");
    }
    assert_eq!(db.read_master(product.id).unwrap(), product);
}

/// Exercise logical corruption that SQLite's structural checks cannot detect. The test
/// restores the original trigger text so the managed schema comparison still succeeds.
fn edit_snapshot(dir: &TempDir, name: &str, edit: impl FnOnce(&Connection)) {
    let copy = Connection::open(dir.path().join("backups").join(name)).unwrap();
    edit(&copy);
    let result: String = copy
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(result, "ok");
    assert!(
        !copy
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

fn without_trigger(connection: &Connection, trigger: &str, edit: impl FnOnce()) {
    let sql: String = connection
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'trigger' AND name = ?1",
            [trigger],
            |row| row.get(0),
        )
        .unwrap();
    connection
        .execute_batch(&format!("DROP TRIGGER {trigger}"))
        .unwrap();
    edit();
    connection.execute_batch(&sql).unwrap();
}

#[test]
fn ac15_rejects_structurally_valid_master_details_that_disagree_with_audit() {
    let (dir, db) = fresh();
    let item = create(&db, article("REVIEW-A"));
    let snapshot = db.create_snapshot().unwrap();
    edit_snapshot(&dir, &snapshot.name, |copy| {
        copy.execute("UPDATE articles SET production_cost_paisa = 1", [])
            .unwrap();
    });
    let later = update(&db, &item, article("REVIEW-B"));
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.read_master(item.id).unwrap(), later);
}

#[test]
fn ac15_rejects_structurally_valid_snapshot_with_broken_master_audit_chain() {
    let (dir, db) = fresh();
    let item = create(&db, article("REVIEW-C"));
    let later = update(&db, &item, article("REVIEW-D"));
    let snapshot = db.create_snapshot().unwrap();
    edit_snapshot(&dir, &snapshot.name, |copy| {
        without_trigger(copy, "audit_log_no_update", || {
            copy.execute(
                "UPDATE audit_log SET master_previous = json_set(master_previous, '$.sellingPrice', '0.01')
                 WHERE action = 'master_update'",
                [],
            ).unwrap();
        });
    });
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.master_history(item.id).unwrap()[0].record, later);
}

#[test]
fn ac15_rejects_structurally_valid_snapshot_with_corrupted_photo_bytes() {
    let (dir, db) = fresh();
    let item = db
        .write_master(&request(json!({
            "operation":"create", "data":article("REVIEW-E"),
            "photo":{"operation":"replace","pngBase64":png(2, 42)}
        })))
        .unwrap();
    let photo = item.photo_id.unwrap();
    let original = db.read_photograph(photo).unwrap().png_base64;
    let snapshot = db.create_snapshot().unwrap();
    edit_snapshot(&dir, &snapshot.name, |copy| {
        without_trigger(copy, "master_photo_update", || {
            let replacement = STANDARD.decode(png(2, 43)).unwrap();
            copy.execute("UPDATE master_photos SET png = ?1", [replacement])
                .unwrap();
        });
    });
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.read_photograph(photo).unwrap().png_base64, original);
}

#[test]
fn ac15_rejects_snapshot_with_a_mismatched_normalized_search_key() {
    let (dir, db) = fresh();
    let location = create(&db, json!({"kind":"location", "name":"Review Junction"}));
    let snapshot = db.create_snapshot().unwrap();
    edit_snapshot(&dir, &snapshot.name, |copy| {
        copy.execute("UPDATE locations SET name_key = 'different'", [])
            .unwrap();
    });
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.read_master(location.id).unwrap(), location);
    assert!(matches!(
        db.write_master(&request(json!({
            "operation":"create",
            "data":{"kind":"location","name":"  REVIEW    junction  "}
        }))),
        Err(Error::MasterDuplicate(_))
    ));
}
