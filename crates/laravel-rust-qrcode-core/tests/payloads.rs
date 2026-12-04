//! Conformance tests for the six PHP payload helpers.

use laravel_rust_qrcode_core::payload::{
    BitcoinOptions, PayloadError, Wifi, WifiSecurity, btc, email, geo, phone_number, sms,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Fixtures {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    out: Output,
}

#[derive(Deserialize)]
struct Output {
    helper: String,
    args: Vec<Value>,
    payload: Option<String>,
}

#[test]
fn matches_php_helpers_and_documented_differences() {
    let fixtures: Fixtures =
        serde_json::from_str(include_str!("../../../conformance/fixtures/helpers.json")).unwrap();
    for Case { id, out } in fixtures.cases {
        let argument = |index| out.args.get(index).unwrap_or(&Value::Null);
        let text = |index| argument(index).as_str();
        let expected = match id.as_str() {
            "sms-body-only" => "sms:?body=hello",
            "sms-reserved-body" => "sms:+15550100?body=a%2Bb%20%26%20c%3F",
            "btc-empty-query" => "bitcoin:addr",
            "geo-small" => "geo:0.00000001,-0.00000002",
            "wifi-open" => "WIFI:S:Cafe;;",
            "wifi-wpa" => "WIFI:T:WPA;S:Cafe;P:demo;H:true;;",
            "wifi-wep" => "WIFI:T:WEP;S:Cafe;P:demo;;",
            "wifi-hidden-bool" => "WIFI:S:Cafe;H:true;;",
            "wifi-visible-bool" => "WIFI:S:Cafe;H:false;;",
            "wifi-delimiter-in-ssid" => "WIFI:S:a\\;P\\:b;;",
            "wifi-distinct-fields" => "WIFI:S:a;P:b;;",
            "wifi-reserved" => r#"WIFI:S:a\,b\:c\;d\"e\\f;P:p\;\:\\q;;"#,
            "email-reserved-recipient" => "mailto:a%3Fb@example.test",
            "email-invalid" | "email-local-domain" | "email-display-name" | "email-unicode-address" => {
                assert!(out.payload.is_none(), "{id}");
                assert_eq!(email(text(0), text(1), text(2)), Err(PayloadError::Email), "{id}");
                continue;
            }
            _ => out
                .payload
                .as_deref()
                .unwrap_or_else(|| panic!("{id}: missing PHP payload")),
        };
        let build = match out.helper.as_str() {
            "email" => email(text(0), text(1), text(2)),
            "geo" => geo(argument(0).as_f64().unwrap(), argument(1).as_f64().unwrap()),
            "phone" => Ok(phone_number(text(0).unwrap())),
            "sms" => Ok(sms(text(0), text(1))),
            "btc" => {
                let mut options = BitcoinOptions::default();
                let amount = (!argument(1).is_null()).then(|| argument(1).to_string());
                options.amount = amount.as_deref();
                options.label = argument(2)["label"].as_str();
                options.message = argument(2)["message"].as_str();
                options.return_address = argument(2)["returnAddress"].as_str();
                btc(text(0).unwrap(), options)
            }
            "wifi" => {
                let args = argument(0);
                let mut wifi = Wifi::new(args["ssid"].as_str().unwrap());
                let security = match args["encryption"].as_str() {
                    Some("WPA") => Some(WifiSecurity::Wpa),
                    Some("WEP") => Some(WifiSecurity::Wep),
                    Some(other) => panic!("{id}: encryption {other}"),
                    None => None,
                };
                if security.is_some() || args["password"].as_str().is_some() {
                    wifi = wifi.with_network_fields(security, args["password"].as_str());
                }
                if let Some(hidden) = args["hidden"]
                    .as_bool()
                    .or_else(|| args["hidden"].as_str().map(|x| x == "true"))
                {
                    wifi = wifi.hidden(hidden);
                }
                Ok(wifi.payload())
            }
            helper => panic!("{id}: untested helper {helper}"),
        };
        assert_eq!(
            build.unwrap_or_else(|error| panic!("{id}: {error}")),
            expected,
            "{id}"
        );
        if id.starts_with("wifi-") || id == "sms-reserved-body" || id == "btc-empty-query" {
            assert_ne!(
                out.payload.as_deref(),
                Some(expected),
                "{id}: expected intentional difference"
            );
        }
    }
}

#[test]
fn rejects_invalid_coordinates_and_amounts() {
    assert_eq!(geo(f64::NAN, 1.0), Err(PayloadError::Coordinates));
    assert_eq!(geo(90.01, 1.0), Err(PayloadError::Coordinates));
    assert_eq!(geo(10.0, -180.01), Err(PayloadError::Coordinates));
    let mut options = BitcoinOptions::default();
    options.amount = Some("1e3");
    assert_eq!(btc("addr", options), Err(PayloadError::BitcoinAmount));
}

#[test]
fn wifi_debug_does_not_expose_password() {
    let wifi = Wifi::new("network").security(WifiSecurity::Wpa, Some("secret-example"));
    assert!(!format!("{wifi:?}").contains("secret-example"));
    assert!(wifi.payload().contains("P:secret-example;"));
}
