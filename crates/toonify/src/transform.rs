use crate::json::Value;
use std::collections::HashSet;

pub fn path_tokens(path: &str) -> Result<Vec<String>, String> {
    let mut tokens = vec![String::new()];
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        match c {
            '.' => tokens.push(String::new()),
            '\\' => match chars.next() {
                Some(c @ ('.' | '\\')) => tokens.last_mut().unwrap().push(c),
                _ => return Err("root path permits only \\. and \\\\ escapes".into()),
            },
            _ => tokens.last_mut().unwrap().push(c),
        }
    }
    Ok(tokens)
}

pub fn fields(text: &str) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    text.split(',')
        .map(|name| {
            if name.is_empty() || !seen.insert(name) {
                Err("fields must contain non-empty, distinct names".into())
            } else {
                Ok(name.to_owned())
            }
        })
        .collect()
}

pub fn select<'v, 'a>(
    mut value: &'v Value<'a>,
    tokens: &[String],
) -> Result<&'v Value<'a>, String> {
    for token in tokens {
        value = match value {
            Value::Object(_) => value.member(token),
            Value::Array(values) => {
                let canonical = token == "0"
                    || (token
                        .as_bytes()
                        .first()
                        .is_some_and(|b| matches!(b, b'1'..=b'9'))
                        && token.bytes().all(|b| b.is_ascii_digit()));
                if canonical {
                    token.parse::<usize>().ok().and_then(|i| values.get(i))
                } else {
                    None
                }
            }
            _ => None,
        }
        .ok_or_else(|| format!("cannot resolve root segment {token:?}"))?;
    }
    Ok(value)
}

pub fn project(value: &mut Value<'_>, fields: &[String]) {
    match value {
        Value::Array(values) => {
            if !values.is_empty() && values.iter().all(|v| matches!(v, Value::Object(_))) {
                for value in values.iter_mut() {
                    if let Value::Object(members) = value {
                        members.retain(|(key, _)| fields.iter().any(|f| f == key));
                        members
                            .sort_by_key(|(key, _)| fields.iter().position(|f| f == key).unwrap());
                    }
                }
            }
            for value in values {
                project(value, fields);
            }
        }
        Value::Object(members) => {
            for (_, value) in members {
                project(value, fields);
            }
        }
        _ => {}
    }
}

pub fn select_owned<'a>(mut value: Value<'a>, tokens: &[String]) -> Result<Value<'a>, String> {
    select(&value, tokens)?;
    for token in tokens {
        value = match value {
            Value::Object(mut members) => {
                let index = members.iter().position(|(k, _)| k == token).unwrap();
                members.swap_remove(index).1
            }
            Value::Array(mut values) => values.swap_remove(token.parse::<usize>().unwrap()),
            _ => unreachable!(),
        };
    }
    Ok(value)
}
