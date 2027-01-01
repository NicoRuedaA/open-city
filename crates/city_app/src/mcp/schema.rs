//! Parámetros de las herramientas. De la misma tabla ([`Param`]) salen el JSON Schema que ve el agente
//! y la comprobación de lo que manda: no pueden decir cosas distintas.

use serde_json::{json, Map, Value};

/// Qué admite un parámetro. Los límites entran.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Number { min: f64, max: f64 },
    Integer { min: i64, max: i64 },
    Flag,
    /// Texto de hasta estos caracteres.
    Text { max: usize },
    Choice(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
    pub required: bool,
    pub about: &'static str,
}

impl Param {
    pub const fn needed(name: &'static str, kind: Kind, about: &'static str) -> Self {
        Self { name, kind, required: true, about }
    }

    pub const fn optional(name: &'static str, kind: Kind, about: &'static str) -> Self {
        Self { name, kind, required: false, about }
    }

    fn schema(&self) -> Value {
        let mut out = match self.kind {
            Kind::Number { min, max } => json!({ "type": "number", "minimum": min, "maximum": max }),
            Kind::Integer { min, max } => json!({ "type": "integer", "minimum": min, "maximum": max }),
            Kind::Flag => json!({ "type": "boolean" }),
            Kind::Text { max } => json!({ "type": "string", "maxLength": max }),
            Kind::Choice(options) => json!({ "type": "string", "enum": options }),
        };
        out["description"] = self.about.into();
        out
    }

    /// Por qué no vale `v`, si no vale.
    fn refuse(&self, v: &Value) -> Option<String> {
        let name = self.name;
        match self.kind {
            Kind::Number { min, max } => match v.as_f64() {
                Some(x) if x.is_finite() && (min..=max).contains(&x) => None,
                Some(_) => Some(format!("«{name}» tiene que estar entre {min} y {max}")),
                None => Some(format!("«{name}» tiene que ser un número")),
            },
            Kind::Integer { min, max } => match whole(v) {
                Some(x) if (min..=max).contains(&x) => None,
                Some(_) => Some(format!("«{name}» tiene que estar entre {min} y {max}")),
                None => Some(format!("«{name}» tiene que ser un número entero")),
            },
            Kind::Flag => (!v.is_boolean()).then(|| format!("«{name}» tiene que ser true o false")),
            Kind::Text { max } => match v.as_str() {
                Some(s) if s.chars().count() <= max => None,
                Some(_) => Some(format!("«{name}» admite como mucho {max} caracteres")),
                None => Some(format!("«{name}» tiene que ser un texto")),
            },
            Kind::Choice(options) => (!v.as_str().is_some_and(|s| options.contains(&s))).then(|| format!("«{name}» tiene que ser uno de estos: {}", options.join(", "))),
        }
    }
}

/// Un entero, también escrito como `3.0`: en JSON Schema es lo mismo.
fn whole(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_f64().filter(|x| x.fract() == 0.0 && x.abs() < 9.0e15).map(|x| x as i64))
}

/// El `inputSchema` de una herramienta.
pub fn schema(params: &[Param]) -> Value {
    let properties: Map<String, Value> = params.iter().map(|p| (p.name.to_owned(), p.schema())).collect();
    let required: Vec<&str> = params.iter().filter(|p| p.required).map(|p| p.name).collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// Argumentos ya comprobados: lo que falta es que no se ha mandado.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args(Map<String, Value>);

impl Args {
    /// Comprueba todo antes de hacer nada. Un `null` cuenta como no mandado.
    pub fn check(params: &[Param], given: Value) -> Result<Self, String> {
        let given = match given {
            Value::Null => Map::new(),
            Value::Object(o) => o,
            _ => return Err("los argumentos tienen que ser un objeto".into()),
        };
        let mut out = Map::new();
        for (name, v) in given {
            let Some(p) = params.iter().find(|p| p.name == name) else {
                // Lo que manda el agente no se repite entero en el error.
                return Err(format!("no existe el parámetro «{}»", name.chars().take(40).collect::<String>()));
            };
            if v.is_null() {
                continue;
            }
            if let Some(why) = p.refuse(&v) {
                return Err(why);
            }
            out.insert(name, v);
        }
        match params.iter().find(|p| p.required && !out.contains_key(p.name)) {
            Some(p) => Err(format!("falta «{}»", p.name)),
            None => Ok(Self(out)),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn number(&self, name: &str) -> Option<f32> {
        self.0.get(name)?.as_f64().map(|x| x as f32)
    }

    pub fn integer(&self, name: &str) -> Option<i64> {
        whole(self.0.get(name)?)
    }

    pub fn flag(&self, name: &str) -> Option<bool> {
        self.0.get(name)?.as_bool()
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS: [Param; 5] = [
        Param::needed("x", Kind::Number { min: -10.0, max: 10.0 }, "metros"),
        Param::optional("n", Kind::Integer { min: 1, max: 20 }, "cuántos"),
        Param::optional("on", Kind::Flag, "encendido"),
        Param::optional("say", Kind::Text { max: 4 }, "texto"),
        Param::optional("mode", Kind::Choice(&["set", "add"]), "cómo"),
    ];

    #[test]
    fn the_schema_closes_the_door_to_anything_else() {
        let s = schema(&PARAMS);
        assert_eq!(s["additionalProperties"], json!(false));
        assert_eq!(s["required"], json!(["x"]));
        assert_eq!(s["properties"]["n"], json!({ "type": "integer", "minimum": 1, "maximum": 20, "description": "cuántos" }));
        assert_eq!(s["properties"]["mode"]["enum"], json!(["set", "add"]));
        assert_eq!(schema(&[])["properties"], json!({}));
    }

    #[test]
    fn good_arguments_come_through() {
        let a = Args::check(&PARAMS, json!({ "x": 2, "n": 3.0, "on": true, "say": "eñes", "mode": "add" })).unwrap();
        assert_eq!((a.number("x"), a.integer("n"), a.flag("on")), (Some(2.0), Some(3), Some(true)));
        assert_eq!((a.text("say"), a.text("mode")), (Some("eñes"), Some("add")));
        let a = Args::check(&PARAMS, json!({ "x": 0.5, "n": null })).unwrap();
        assert!(!a.has("n") && a.has("x"));
        assert_eq!(Args::check(&[], Value::Null), Ok(Args::default()));
    }

    #[test]
    fn bad_arguments_say_why() {
        for (bad, why) in [
            (json!({}), "falta «x»"),
            (json!({ "x": null }), "falta «x»"),
            (json!({ "x": "2" }), "un número"),
            (json!({ "x": 10.5 }), "entre -10 y 10"),
            (json!({ "x": 1e300 }), "entre -10 y 10"),
            (json!({ "x": 1, "n": 2.5 }), "entero"),
            (json!({ "x": 1, "n": 0 }), "entre 1 y 20"),
            (json!({ "x": 1, "on": 1 }), "true o false"),
            (json!({ "x": 1, "say": "largo" }), "4 caracteres"),
            (json!({ "x": 1, "mode": "quitar" }), "set, add"),
            (json!({ "x": 1, "otro": 1 }), "no existe"),
            (json!([1]), "un objeto"),
        ] {
            let e = Args::check(&PARAMS, bad.clone()).unwrap_err();
            assert!(e.contains(why), "{bad}: {e}");
        }
    }
}
