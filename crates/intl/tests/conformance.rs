//! The Unicode `MessageFormat` WG test suite (`tests/mf2/`), run against torso-intl.

use std::path::Path;

use serde_json::Value as Json;
use torso_intl::{BidiIsolation, IntlError, Message, Value};

/// Tests skipped, by source, with why.
const SKIPPED: &[(&str, &str)] = &[];

fn skip_reason(test: &Json) -> Option<&'static str> {
    let src = test["src"].as_str().unwrap_or_default();
    if src.contains(":test:") {
        return Some("uses the suite's own test functions");
    }
    SKIPPED.iter().find(|(s, _)| *s == src).map(|(_, why)| *why)
}

fn params(test: &Json) -> Vec<(String, Value)> {
    test["params"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .map(|p| {
                    let name = p["name"].as_str().unwrap_or_default().to_owned();
                    let v = match &p["value"] {
                        Json::String(s) => Value::String(s.clone()),
                        Json::Number(n) => Value::Number(n.as_f64().unwrap_or(f64::NAN)),
                        Json::Bool(b) => Value::String(b.to_string()),
                        other => Value::String(other.to_string()),
                    };
                    (name, v)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn error_types(test: &Json) -> Option<Vec<String>> {
    test.get("expErrors").and_then(Json::as_array).map(|es| {
        es.iter()
            .map(|e| e["type"].as_str().unwrap_or_default().to_owned())
            .collect()
    })
}

fn run(test: &Json) -> Result<(), String> {
    let src = test["src"].as_str().unwrap_or_default();
    let locale = test["locale"].as_str().unwrap_or("en-US").to_owned();
    let bidi = match test["bidiIsolation"].as_str() {
        Some("default") => BidiIsolation::Default,
        _ => BidiIsolation::None,
    };
    let expected_errors = error_types(test);
    let message = match Message::parse(src) {
        Ok(m) => m,
        Err(e) => {
            let code = match &e {
                IntlError::Syntax { .. } => "syntax-error".to_owned(),
                other => other.code().to_owned(),
            };
            return match &expected_errors {
                Some(es) if es.first() == Some(&code) => Ok(()),
                _ => Err(format!("unexpected {code}: {e}")),
            };
        }
    };
    let formatted = message.format(&[locale], &params(test));
    let out = formatted.to_string_with(bidi);
    if let Some(exp) = test["exp"].as_str()
        && out != exp
    {
        return Err(format!(
            "got {out:?}, expected {exp:?} (errors: {:?})",
            formatted.errors
        ));
    }
    if let Some(mut exp) = expected_errors {
        let mut got: Vec<String> = formatted
            .errors
            .iter()
            .map(|e| e.kind.code().to_owned())
            .collect();
        exp.sort();
        got.sort();
        if exp != got {
            return Err(format!("errors {got:?}, expected {exp:?}; output {out:?}"));
        }
    }
    Ok(())
}

#[test]
fn wg_suite() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mf2");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir)
        .unwrap()
        .chain(std::fs::read_dir(dir.join("functions")).unwrap())
    {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            files.push(path);
        }
    }
    files.sort();
    let (mut passed, mut skipped, mut failures) = (0, 0, Vec::new());
    for path in &files {
        let suite: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let defaults = suite["defaultTestProperties"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        for test in suite["tests"].as_array().unwrap() {
            let mut t = defaults.clone();
            for (k, v) in test.as_object().unwrap() {
                t.insert(k.clone(), v.clone());
            }
            let t = Json::Object(t);
            if skip_reason(&t).is_some() {
                skipped += 1;
                continue;
            }
            match run(&t) {
                Ok(()) => passed += 1,
                Err(why) => failures.push(format!(
                    "{}: {:?}\n    {why}",
                    path.file_name().unwrap().to_string_lossy(),
                    t["src"].as_str().unwrap_or_default()
                )),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} passed, {skipped} skipped, {} failed:\n{}",
        passed,
        failures.len(),
        failures.join("\n")
    );
    assert!(passed > 300, "only {passed} tests ran");
}
