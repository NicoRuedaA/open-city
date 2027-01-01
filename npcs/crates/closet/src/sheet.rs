//! What `garment.toml` says.

use std::sync::Arc;

use body_core::{Fit, Garment, GarmentKind};
use face_core::{ADULT, CITIZEN_AGES, Extra, Mesh, Presentation, Sheet};
use toml::{Table, Value};

/// Section of the importer, which has its own checks. Only the line where it cuts
/// sleeves off matters here.
const IMPORTER: &str = "model";

pub fn parse(id: &str, text: &str) -> Result<Garment, String> {
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| error.to_string())?;
    let known = ["name", "kind", "brand", "wearer", "with", "fit", IMPORTER];
    only(&table, &known)?;
    let name = text_of(&table, "name")?.unwrap_or(id).to_owned();
    let kind = text_of(&table, "kind")?.ok_or("it needs a kind")?;
    let kind = (GarmentKind::ALL.into_iter())
        .find(|own| own.key() == kind)
        .ok_or_else(|| {
            let all = GarmentKind::ALL.map(GarmentKind::key).join(", ");
            format!("unknown kind {kind}: use one of {all}")
        })?;

    let wearer = part(&table, "wearer")?;
    only(&wearer, &["sex", "ages", "trade", "uniform"])?;
    let presentation = match text_of(&wearer, "sex")? {
        None | Some("any") => None,
        Some("feminine") => Some(Presentation::Feminine),
        Some("masculine") => Some(Presentation::Masculine),
        Some(other) => return Err(format!("unknown sex {other}: feminine, masculine or any")),
    };
    let ages = match wearer.get("ages") {
        None => (ADULT, *CITIZEN_AGES.end()),
        Some(value) => {
            let ages = numbers::<2>(value, "ages")?.map(|age| age as u8);
            (ages[0].max(ADULT), ages[1].min(*CITIZEN_AGES.end()))
        }
    };
    if ages.0 > ages.1 {
        return Err("no adult has these ages".into());
    }

    let trade = match text_of(&wearer, "trade")? {
        None => 0,
        Some(trade) => {
            let all = Extra::Trade.names();
            let found = all.iter().position(|own| *own == trade);
            found.ok_or_else(|| format!("unknown trade {trade}: use {}", all.join(", ")))? as u8
        }
    };

    let uniform = text_of(&wearer, "uniform")?.map(str::to_owned);
    if uniform.is_some() && trade == 0 {
        return Err("a uniform needs a trade".into());
    }

    let with = part(&table, "with")?;
    only(&with, &["tops", "bottoms"])?;
    Ok(Garment {
        id: id.to_owned(),
        name,
        kind,
        presentation,
        ages,
        trade,
        uniform,
        tops: options(&with, "tops", Extra::StreetTop)?,
        bottoms: options(&with, "bottoms", Extra::StreetBottom)?,
        fit: Fit {
            seam: seam(&part(&table, IMPORTER)?)?,
            ..fit(kind, &part(&table, "fit")?)?
        },
        shape: Mesh::default(),
        arms: None,
        sheet: Arc::new(Sheet::plain([128; 3])),
    })
}

fn seam(model: &Table) -> Result<Option<[[f64; 2]; 2]>, String> {
    let first = (model.get("split").and_then(Value::as_array)).and_then(|rules| rules.first());
    let Some(rule) = first else {
        return Ok(None);
    };
    let end = |key: &str| {
        let value = rule.get(key).ok_or(format!("split needs {key}"))?;
        numbers(value, key)
    };
    Ok(Some([end("from")?, end("to")?]))
}

fn fit(kind: GarmentKind, table: &Table) -> Result<Fit, String> {
    let mut fit = Fit::of(kind);
    for (key, value) in table {
        let slot = match key.as_str() {
            "cuff" => {
                fit.cuff = Some(numbers(value, key)?);
                continue;
            }
            "strap" => {
                fit.strap = Some(numbers(value, key)?);
                continue;
            }
            "lift" => &mut fit.lift,
            "ahead" => &mut fit.ahead,
            "wide" => &mut fit.wide,
            "deep" => &mut fit.deep,
            "sleeve" => &mut fit.sleeve,
            "room" => &mut fit.room,
            "tuck" => &mut fit.tuck,
            "waist" => &mut fit.waist,
            "hem" => &mut fit.hem,
            "heel" => &mut fit.heel,
            _ => return Err(format!("unknown key {key} in fit")),
        };
        *slot = number(value, key)?;
    }
    Ok(fit)
}

fn only(table: &Table, known: &[&str]) -> Result<(), String> {
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(format!("unknown key {key}: use {}", known.join(", "))),
        None => Ok(()),
    }
}

fn part(table: &Table, key: &str) -> Result<Table, String> {
    match table.get(key) {
        None => Ok(Table::new()),
        Some(Value::Table(own)) => Ok(own.clone()),
        Some(_) => Err(format!("{key} must be a section")),
    }
}

fn text_of<'a>(table: &'a Table, key: &str) -> Result<Option<&'a str>, String> {
    match table.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or(format!("{key} must be text")),
    }
}

fn number(value: &Value, key: &str) -> Result<f64, String> {
    let whole = value.as_integer().map(|value| value as f64);
    let number = value.as_float().or(whole).filter(|value| value.is_finite());
    number.ok_or(format!("{key} must be a number"))
}

fn numbers<const N: usize>(value: &Value, key: &str) -> Result<[f64; N], String> {
    let wrong = || format!("{key} must be a list of {N} numbers");
    let list = value.as_array().ok_or_else(wrong)?;
    let list: Vec<f64> = list
        .iter()
        .map(|v| number(v, key))
        .collect::<Result<_, _>>()?;
    list.try_into().map_err(|_| wrong())
}

fn options(table: &Table, key: &str, item: Extra) -> Result<Vec<u8>, String> {
    let Some(value) = table.get(key) else {
        return Ok(Vec::new());
    };
    let list = value.as_array().ok_or(format!("{key} must be a list"))?;
    (list.iter())
        .map(|value| {
            let name = value.as_str().unwrap_or_default();
            let found = item.names().iter().position(|own| *own == name);
            let found = found.ok_or_else(|| {
                format!("unknown {name} in {key}: use {}", item.names().join(", "))
            })?;
            Ok(found as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_say_where_a_garment_goes() {
        let text = "kind = \"jacket\"\n[wearer]\nsex = \"feminine\"\nages = [12, 60]\n\
            [with]\ntops = [\"shirt\"]\n[fit]\nlift = -0.01\ncuff = [0.3, 0.1]\n[model]\nfile = \"x\"";
        let garment = parse("coat", text).unwrap();
        assert_eq!(garment.kind, GarmentKind::Jacket);
        assert_eq!(garment.name, "coat");
        // Minors never wear them, whatever the sheet says.
        assert_eq!(garment.ages, (ADULT, 60));
        assert_eq!(garment.tops, [4]);
        assert_eq!(garment.fit.lift, -0.01);
        assert_eq!(garment.fit.cuff, Some([0.3, 0.1]));
    }

    #[test]
    fn mistakes_have_a_message() {
        for (text, message) in [
            ("name = \"x\"", "needs a kind"),
            ("kind = \"hat\"", "unknown kind hat"),
            ("kind = \"top\"\ncolour = 1", "unknown key colour"),
            ("kind = \"top\"\n[with]\ntops = [\"cape\"]", "unknown cape"),
            (
                "kind = \"top\"\n[fit]\nlift = \"high\"",
                "lift must be a number",
            ),
            ("kind = \"top\"\n[wearer]\nages = [3, 9]", "no adult"),
        ] {
            let error = parse("x", text).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }
}
