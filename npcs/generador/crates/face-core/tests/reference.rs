//! Compares every identity operation with recorded output of the JavaScript original.
//! Regenerate the recording with `reference/generate.mjs`.

use std::collections::BTreeMap;

use face_core::{CodeError, Feature, Presentation, Profile, hash_seed};

const REFERENCE: &str = include_str!("../../../reference/identity.tsv");

fn presentation(text: &str) -> Presentation {
    match text {
        "masculine" => Presentation::Masculine,
        "feminine" => Presentation::Feminine,
        "neutral" => Presentation::Neutral,
        other => panic!("unknown presentation {other}"),
    }
}

fn feature(key: &str) -> Feature {
    *Feature::ALL
        .iter()
        .find(|feature| feature.key() == key)
        .unwrap_or_else(|| panic!("unknown feature {key}"))
}

fn parse(code: &str) -> Profile {
    code.parse()
        .unwrap_or_else(|error| panic!("{code}: {error}"))
}

#[test]
fn matches_the_javascript_original() {
    let mut checked = BTreeMap::new();
    for (index, line) in REFERENCE.lines().enumerate() {
        let fields: Vec<&str> = line.split('\t').collect();
        let context = format!("identity.tsv:{}: {line}", index + 1);
        let (profile, expected) = match fields[..] {
            ["text", seed, age, who, code, values, assets] => {
                let profile =
                    Profile::classic(hash_seed(seed), age.parse().unwrap(), presentation(who));
                let join = |read: &dyn Fn(Feature) -> String| {
                    // The original has no hats.
                    let known = Feature::ALL
                        .iter()
                        .filter(|&&item| item != Feature::Headwear);
                    let all: Vec<_> = known.map(|&item| read(item)).collect();
                    all.join(",")
                };
                assert_eq!(
                    join(&|item| profile.get(item).to_string()),
                    values,
                    "{context}"
                );
                assert_eq!(
                    join(&|item| profile.asset(item).to_string()),
                    assets,
                    "{context}"
                );
                (profile, code)
            }
            ["number", seed, age, who, code] => (
                Profile::classic(
                    seed.parse().unwrap(),
                    age.parse().unwrap(),
                    presentation(who),
                ),
                code,
            ),
            // SF1 codes and non-canonical SF2 codes.
            ["parse", input, code] => (parse(input), code),
            ["set", input, key, value, code] => (
                parse(input).with(feature(key), value.parse().unwrap()),
                code,
            ),
            ["cycle", input, key, delta, code] => (
                parse(input).cycled(feature(key), delta.parse().unwrap()),
                code,
            ),
            ["age", input, age, code] => (parse(input).with_age(age.parse().unwrap()), code),
            ["present", input, who, code] => {
                (parse(input).with_presentation(presentation(who)), code)
            }
            ["reject", input] => {
                assert!(input.parse::<Profile>().is_err(), "{context}");
                *checked.entry(fields[0]).or_insert(0) += 1;
                continue;
            }
            _ => panic!("unknown record: {context}"),
        };
        assert_eq!(profile.to_string(), expected, "{context}");
        assert_eq!(parse(expected), profile, "{context}");
        *checked.entry(fields[0]).or_insert(0) += 1;
    }
    println!("{checked:?}");
    for kind in ["text", "number", "parse", "set", "cycle", "age", "present"] {
        assert!(checked[kind] >= 1000, "{kind}: too few records");
    }
    assert!(checked["reject"] >= 10);
}

#[test]
fn reports_why_a_code_is_rejected() {
    let code = Profile::classic(7, 24, Presentation::Neutral).to_string();
    let truncated = &code[..code.len() - 1];
    assert_eq!(truncated.parse::<Profile>(), Err(CodeError::Damaged));
    assert_eq!("hello".parse::<Profile>(), Err(CodeError::Unrecognized));
}
