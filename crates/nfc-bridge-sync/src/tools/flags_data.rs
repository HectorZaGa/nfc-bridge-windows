//! Atlas RGBA (24x24 circular anti-aliased) de las 47 banderas de divisas desde `res/drawable/flag_*.xml`.

pub const FLAG_DIM: usize = 24;
static FLAGS_RGBA: &[u8] = include_bytes!("../../assets/currency_flags_24.rgba");

pub fn flag_rgba_for_currency(currency_code: &str) -> Option<&'static [u8]> {
    let iso = match currency_code.trim().to_ascii_uppercase().as_str() {
        "USD" => "US", "EUR" => "EU", "PEN" => "PE", "GBP" => "GB", "JPY" => "JP",
        "MXN" => "MX", "COP" => "CO", "CLP" => "CL", "ARS" => "AR", "BRL" => "BR",
        "CAD" => "CA", "AUD" => "AU", "CHF" => "CH", "CNY" => "CN", "KRW" => "KR",
        "INR" => "IN", "BOB" => "BO", "UYU" => "UY", "PYG" => "PY", "DOP" => "DO",
        "CRC" => "CR", "GTQ" => "GT", "HNL" => "HN", "NIO" => "NI", "PAB" => "PA",
        "VES" => "VE", "SEK" => "SE", "NOK" => "NO", "DKK" => "DK", "PLN" => "PL",
        "CZK" => "CZ", "HUF" => "HU", "RON" => "RO", "TRY" => "TR", "RUB" => "RU",
        "ZAR" => "ZA", "AED" => "AE", "SAR" => "SA", "ILS" => "IL", "SGD" => "SG",
        "HKD" => "HK", "TWD" => "TW", "THB" => "TH", "PHP" => "PH", "IDR" => "ID",
        "MYR" => "MY", "NZD" => "NZ",
        _ => return None,
    };
    let idx: usize = match iso {
        "AE" => 0,
        "AR" => 1,
        "AU" => 2,
        "BO" => 3,
        "BR" => 4,
        "CA" => 5,
        "CH" => 6,
        "CL" => 7,
        "CN" => 8,
        "CO" => 9,
        "CR" => 10,
        "CZ" => 11,
        "DK" => 12,
        "DO" => 13,
        "EU" => 14,
        "GB" => 15,
        "GT" => 16,
        "HK" => 17,
        "HN" => 18,
        "HU" => 19,
        "ID" => 20,
        "IL" => 21,
        "IN" => 22,
        "JP" => 23,
        "KR" => 24,
        "MX" => 25,
        "MY" => 26,
        "NI" => 27,
        "NO" => 28,
        "NZ" => 29,
        "PA" => 30,
        "PE" => 31,
        "PH" => 32,
        "PL" => 33,
        "PY" => 34,
        "RO" => 35,
        "RU" => 36,
        "SA" => 37,
        "SE" => 38,
        "SG" => 39,
        "TH" => 40,
        "TR" => 41,
        "TW" => 42,
        "US" => 43,
        "UY" => 44,
        "VE" => 45,
        "ZA" => 46,
        _ => return None,
    };
    let stride = FLAG_DIM * FLAG_DIM * 4;
    let start = idx * stride;
    FLAGS_RGBA.get(start..start + stride)
}
