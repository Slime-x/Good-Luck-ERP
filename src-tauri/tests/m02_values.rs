use good_luck_footwear_erp::{
    Error,
    calendar::{BusinessDate, Calendar, nepal_today, supported_dates},
    values::{MaterialQuantity, Money, Pairs, cumulative_estimated_margin},
};
use time::{
    Date, OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description,
};

fn money(paisa: i64) -> Money {
    Money::from_paisa(paisa)
}

#[test]
fn ac02_exact_amounts_pairs_and_material_scale() {
    let penny: Money = "0.01".parse().unwrap();
    assert_eq!(penny.paisa(), 1);
    assert_eq!(penny.checked_add(penny).unwrap().to_string(), "0.02");
    assert_eq!(
        "92233720368547758.07".parse::<Money>().unwrap().paisa(),
        i64::MAX
    );
    let min: Money = "-92233720368547758.08".parse().unwrap();
    assert_eq!(min.paisa(), i64::MIN);
    assert_eq!(min.to_string(), "-92233720368547758.08");
    assert!(matches!(
        "92233720368547758.08".parse::<Money>(),
        Err(Error::Overflow)
    ));
    assert!(matches!(
        "9223372036854775808".parse::<Pairs>(),
        Err(Error::Overflow)
    ));
    assert!(matches!(
        "9223372036854.775808".parse::<MaterialQuantity>(),
        Err(Error::Overflow)
    ));
    assert_eq!(
        money(95000)
            .checked_times_pairs("100".parse().unwrap())
            .unwrap()
            .paisa(),
        9_500_000
    );
    assert!(
        money(i64::MAX)
            .checked_times_pairs(Pairs::from_pairs(2))
            .is_err()
    );
    assert!(money(i64::MAX).checked_add(penny).is_err());
    assert!(money(i64::MIN).checked_sub(penny).is_err());
    let received: MaterialQuantity = "1.25".parse().unwrap();
    let used: MaterialQuantity = "0.30".parse().unwrap();
    assert_eq!(received.checked_sub(used).unwrap().millionths(), 950000);
    assert_eq!(received.checked_sub(used).unwrap().to_string(), "0.950000");
    assert!(
        MaterialQuantity::from_millionths(i64::MAX)
            .checked_add(MaterialQuantity::from_millionths(1))
            .is_err()
    );
    assert!(
        Pairs::from_pairs(i64::MAX)
            .checked_add(Pairs::from_pairs(1))
            .is_err()
    );
    assert!(
        Pairs::from_pairs(i64::MIN)
            .checked_sub(Pairs::from_pairs(1))
            .is_err()
    );
    assert_eq!(
        penny
            .checked_times_material("0.5".parse().unwrap())
            .unwrap()
            .paisa(),
        1
    );
    assert_eq!(
        penny
            .checked_times_material("-0.5".parse().unwrap())
            .unwrap()
            .paisa(),
        -1
    );
    assert!(
        money(i64::MAX)
            .checked_times_material("2".parse().unwrap())
            .is_err()
    );
    assert_eq!(
        serde_json::to_string(&money(i64::MAX)).unwrap(),
        "\"92233720368547758.07\""
    );
}

#[test]
fn ac02_invalid_decimals_and_sign_rules() {
    for value in [
        "0.001", "12.", ".5", "1e3", " 1", "NaN", "+1", "१२", "", "-", "1,000", "2.3.4",
    ] {
        assert!(value.parse::<Money>().is_err(), "{value}");
    }
    assert!("0.0000001".parse::<MaterialQuantity>().is_err());
    assert!("1.0".parse::<Pairs>().is_err());
    assert!(money(-1).nonnegative().is_err());
    assert!(Pairs::from_pairs(-1).nonnegative().is_err());
    assert!(MaterialQuantity::from_millionths(-1).nonnegative().is_err());
}

#[test]
fn ac02_d03_cumulative_rounding_matches_settlement_and_keeps_unknown_cost() {
    let estimate = |face, cost: Option<i64>, cash, waiver| {
        cumulative_estimated_margin(money(face), cost.map(money), money(cash), money(waiver))
    };
    assert_eq!(
        estimate(9_500_000, Some(7_500_000), 4_750_000, 0).unwrap(),
        Some(money(1_000_000))
    );
    assert_eq!(
        estimate(9_500_000, Some(7_500_000), 9_000_000, 500_000).unwrap(),
        Some(money(1_500_000))
    );
    assert_eq!(estimate(0, Some(20), 0, 0).unwrap(), Some(money(-20)));
    assert_eq!(estimate(3, None, 2, 0).unwrap(), None);
    assert_eq!(estimate(2, Some(1), 1, 0).unwrap(), Some(money(1)));
    assert_eq!(estimate(2, Some(3), 1, 0).unwrap(), Some(money(-1)));
    assert_eq!(
        estimate(i64::MAX, Some(i64::MAX), i64::MAX, 0).unwrap(),
        Some(money(0))
    );
    assert!(matches!(
        estimate(i64::MAX, Some(1), i64::MAX, 1),
        Err(Error::Overflow)
    ));
    assert!(estimate(3, Some(1), 2, 2).is_err());
    assert!(estimate(3, Some(-1), 1, 0).is_err());
    let mut previous = money(0);
    let mut sum = money(0);
    for (cash, waiver) in [(1, 0), (2, 0), (3, 0), (3, 1)] {
        let cumulative = estimate(4, Some(3), cash, waiver).unwrap().unwrap();
        sum = sum
            .checked_add(cumulative.checked_sub(previous).unwrap())
            .unwrap();
        previous = cumulative;
    }
    assert_eq!(sum, estimate(4, Some(3), 3, 1).unwrap().unwrap());
}

#[test]
fn ac02_bs_calendar_matches_published_dates_and_round_trips_every_day() {
    for (bs, ad) in [
        ("2063-01-01", "2006-04-14"), // Nepal Telecommunications Authority
        ("2071-04-01", "2014-07-17"), // NTA Shrawan report
        ("2074-01-01", "2017-04-14"), // Office of the President of Nepal
        ("2078-04-01", "2021-07-16"), // NTA Shrawan report
        ("2079-04-01", "2022-07-17"), // NTA Shrawan report
        ("2080-04-01", "2023-07-17"), // Sanskritik Sansthan fiscal-year report
        ("2081-01-01", "2024-04-13"),
        ("2082-01-01", "2025-04-14"),
        ("2083-01-01", "2026-04-14"),
        ("2083-02-12", "2026-05-26"),
        ("2083-03-32", "2026-07-16"),
        ("2083-04-01", "2026-07-17"),
        ("2083-04-07", "2026-07-23"),
        ("2083-07-04", "2026-10-21"),
        ("2083-12-07", "2027-03-21"),
        ("2083-12-30", "2027-04-13"),
    ] {
        let dates = BusinessDate::parse(Calendar::Bs, bs).unwrap().calendars();
        assert_eq!(dates.ad, ad, "{bs}");
        assert_eq!(
            BusinessDate::parse(Calendar::Ad, ad).unwrap().calendars(),
            dates
        );
    }
    let (start, end) = supported_dates();
    let mut day = Date::parse(&start.ad, format_description!("[year]-[month]-[day]")).unwrap();
    let last = Date::parse(&end.ad, format_description!("[year]-[month]-[day]")).unwrap();
    let mut count = 0;
    while day <= last {
        let ad = BusinessDate::parse(Calendar::Ad, &day.to_string()).unwrap();
        assert_eq!(
            BusinessDate::parse(Calendar::Bs, &ad.calendars().bs).unwrap(),
            ad
        );
        day = day.next_day().unwrap();
        count += 1;
    }
    assert_eq!(count, 7670);
}

#[test]
fn ac02_strict_dates_and_nepal_midnight() {
    for (calendar, date) in [
        (Calendar::Ad, "2026-02-29"),
        (Calendar::Ad, "2026-7-17"),
        (Calendar::Ad, "2026-07-00"),
        (Calendar::Ad, "2027-04-14"),
        (Calendar::Bs, "2083-08-30"),
        (Calendar::Bs, "2083-13-01"),
        (Calendar::Bs, "2084-01-01"),
    ] {
        assert!(BusinessDate::parse(calendar, date).is_err(), "{date}");
    }
    let before = OffsetDateTime::parse("2026-07-16T18:14:59.999Z", &Rfc3339).unwrap();
    let midnight = OffsetDateTime::parse("2026-07-16T18:15:00Z", &Rfc3339).unwrap();
    assert_eq!(nepal_today(before).to_string(), "2026-07-16");
    assert_eq!(nepal_today(midnight).to_string(), "2026-07-17");
    let next = "2026-07-17".parse::<BusinessDate>().unwrap();
    let previous = "2026-07-16".parse::<BusinessDate>().unwrap();
    assert!(matches!(
        next.validate_posting(before, true),
        Err(Error::FutureDate)
    ));
    assert!(next.validate_posting(midnight, false).is_ok());
    assert!(matches!(
        previous.validate_posting(midnight, false),
        Err(Error::BackdateConfirmation)
    ));
    assert!(previous.validate_posting(midnight, true).is_ok());
}

#[test]
fn ac02_supported_gregorian_leap_days_have_exact_bs_pairs() {
    for (ad, bs) in [
        ("2008-02-29", "2064-11-17"),
        ("2012-02-29", "2068-11-17"),
        ("2016-02-29", "2072-11-17"),
        ("2020-02-29", "2076-11-17"),
        ("2024-02-29", "2080-11-17"),
    ] {
        let date = ad.parse::<BusinessDate>().unwrap();
        assert_eq!(date.calendars().bs, bs);
        assert_eq!(BusinessDate::parse(Calendar::Bs, bs).unwrap(), date);
    }
}

#[test]
fn ac02_out_of_range_errors_report_both_bounds_and_how_to_proceed() {
    for (calendar, value) in [
        (Calendar::Bs, "2062-12-31"),
        (Calendar::Bs, "2084-01-01"),
        (Calendar::Bs, "2100-01-01"),
        (Calendar::Ad, "2006-04-13"),
        (Calendar::Ad, "2027-04-14"),
        (Calendar::Ad, "2044-02-29"),
    ] {
        let error = BusinessDate::parse(calendar, value).unwrap_err();
        assert_eq!(error.code(), "dateOutOfRange");
        let message = error.to_string();
        for detail in [
            "2063-01-01",
            "2083-12-30",
            "2006-04-14",
            "2027-04-13",
            "ERP release",
        ] {
            assert!(message.contains(detail), "{message}");
        }
    }
}

#[test]
fn ac02_financial_rounding_matches_integer_half_thresholds() {
    let expected = |numerator: i128, divisor: i128| {
        i64::try_from(numerator.signum() * ((2 * numerator.abs() + divisor) / (2 * divisor)))
            .unwrap()
    };
    for face in 1..=12_i64 {
        for cost in 0..=20_i64 {
            for cash in 0..=face {
                for waiver in 0..=face - cash {
                    let numerator = i128::from(cash * face - cost * (cash + waiver));
                    let estimated = cumulative_estimated_margin(
                        money(face),
                        Some(money(cost)),
                        money(cash),
                        money(waiver),
                    )
                    .unwrap()
                    .unwrap();
                    assert_eq!(estimated.paisa(), expected(numerator, i128::from(face)));
                }
            }
        }
    }
    let max = i64::MAX;
    assert_eq!(
        cumulative_estimated_margin(money(max), Some(money(max)), money(0), money(max)).unwrap(),
        Some(money(-max)),
    );
    for price in [i64::MIN, -1, 0, 1, i64::MAX] {
        for millionths in [
            -1_000_000, -500_001, -500_000, -499_999, 499_999, 500_000, 500_001, 1_000_000,
        ] {
            let quantity = MaterialQuantity::from_millionths(millionths);
            let actual = money(price).checked_times_material(quantity);
            if price == i64::MIN && millionths == -1_000_000 {
                assert!(matches!(actual, Err(Error::Overflow)));
            } else {
                assert_eq!(
                    actual.unwrap().paisa(),
                    expected(i128::from(price) * i128::from(millionths), 1_000_000)
                );
            }
        }
    }
}
