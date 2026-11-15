use std::cmp::Ordering;

pub fn canonical(raw: &str) -> String {
    let negative = raw.starts_with('-');
    let unsigned = raw.trim_start_matches('-');
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let integer_digits = mantissa.find('.').unwrap_or(mantissa.len());
    let digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    let leading = digits.len() - digits.trim_start_matches('0').len();
    let coefficient = digits.trim_matches('0');
    if coefficient.is_empty() {
        return "0".into();
    }
    let shift = integer_digits as i128 - leading as i128 - 1;
    let scientific_exponent = add_signed(exponent, shift);
    let mut out = if negative {
        "-".to_owned()
    } else {
        String::new()
    };
    match scientific_exponent.parse::<i32>() {
        Ok(e @ -6..=20) => {
            let point = e + 1;
            if point <= 0 {
                out.push_str("0.");
                out.extend(std::iter::repeat_n('0', (-point) as usize));
                out.push_str(coefficient);
            } else if point as usize >= coefficient.len() {
                out.push_str(coefficient);
                out.extend(std::iter::repeat_n('0', point as usize - coefficient.len()));
            } else {
                let point = point as usize;
                out.push_str(&coefficient[..point]);
                out.push('.');
                out.push_str(&coefficient[point..]);
            }
        }
        _ => {
            out.push(coefficient.as_bytes()[0] as char);
            if coefficient.len() > 1 {
                out.push('.');
                out.push_str(&coefficient[1..]);
            }
            out.push('e');
            if !scientific_exponent.starts_with('-') {
                out.push('+');
            }
            out.push_str(&scientific_exponent);
        }
    }
    out
}

fn magnitude(text: &str) -> &str {
    let digits = text.trim_start_matches(['+', '-']).trim_start_matches('0');
    if digits.is_empty() { "0" } else { digits }
}

fn add_signed(exponent: &str, offset: i128) -> String {
    let offset_text = offset.to_string();
    let a = magnitude(exponent);
    let b = magnitude(&offset_text);
    let an = exponent.starts_with('-') && a != "0";
    let bn = offset < 0;
    let (negative, digits) = if an == bn {
        (an, add_magnitudes(a, b))
    } else {
        match a.len().cmp(&b.len()).then_with(|| a.cmp(b)) {
            Ordering::Greater => (an, subtract_magnitudes(a, b)),
            Ordering::Less => (bn, subtract_magnitudes(b, a)),
            Ordering::Equal => (false, "0".to_owned()),
        }
    };
    if negative && digits != "0" {
        format!("-{digits}")
    } else {
        digits
    }
}

fn add_magnitudes(a: &str, b: &str) -> String {
    let mut out = Vec::new();
    let mut left = a.bytes().rev();
    let mut right = b.bytes().rev();
    let mut carry = 0;
    loop {
        let x = left.next();
        let y = right.next();
        if x.is_none() && y.is_none() && carry == 0 {
            break;
        }
        let sum = x.map_or(0, |b| b - b'0') + y.map_or(0, |b| b - b'0') + carry;
        out.push(b'0' + sum % 10);
        carry = sum / 10;
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

fn subtract_magnitudes(a: &str, b: &str) -> String {
    let mut out = Vec::new();
    let mut right = b.bytes().rev();
    let mut borrow = 0i16;
    for x in a.bytes().rev() {
        let mut digit = (x - b'0') as i16 - right.next().map_or(0, |b| (b - b'0') as i16) - borrow;
        borrow = i16::from(digit < 0);
        if digit < 0 {
            digit += 10;
        }
        out.push(b'0' + digit as u8);
    }
    while out.len() > 1 && out.last() == Some(&b'0') {
        out.pop();
    }
    out.reverse();
    String::from_utf8(out).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_exponents_cross_zero_and_carry_without_machine_integer_limits() {
        for (raw, expected) in [
            ("-0e9999999999999999999999999", "0"),
            ("0.0100e+0002", "1"),
            ("100e-2", "1"),
            ("1e-6", "0.000001"),
            ("999e-9", "9.99e-7"),
            ("10e-7", "0.000001"),
            ("1e20", "100000000000000000000"),
            ("9.999e20", "999900000000000000000"),
            ("0.1e-999999999999999999999", "1e-1000000000000000000000"),
            ("0.001e999999999999999999999", "1e+999999999999999999996"),
            (
                "1.00000000000000000000000000000001",
                "1.00000000000000000000000000000001",
            ),
        ] {
            assert_eq!(canonical(raw), expected, "{raw}");
        }
    }
}
