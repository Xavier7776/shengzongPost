pub fn date(s: &str) -> bool {
    calendar_date(s) && ("1900-01-01"..="2100-12-31").contains(&s)
}
pub fn calendar_date(s: &str) -> bool {
    if s.len() != 10
        || !s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 4 | 7) {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
    {
        return false;
    }
    let year = s[..4].parse::<u32>().unwrap_or_default();
    let month = s[5..7].parse::<usize>().unwrap_or_default();
    let day = s[8..].parse::<u32>().unwrap_or_default();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        0,
        31,
        28 + u32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    (1000..=9999).contains(&year) && day > 0 && day <= *days.get(month).unwrap_or(&0)
}
