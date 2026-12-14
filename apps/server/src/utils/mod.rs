use rand::Rng;

const ROOM_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

pub fn generate_room_code() -> String {
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| {
            let idx = rng.gen_range(0..ROOM_CODE_ALPHABET.len());
            ROOM_CODE_ALPHABET[idx] as char
        })
        .collect()
}

pub fn normalize_room_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Some(trimmed)
    } else {
        None
    }
}

pub fn rank_title_for_xp(xp: i32) -> &'static str {
    match xp {
        0..=299 => "Cadet",
        300..=899 => "Ensign",
        900..=1999 => "Lieutenant",
        2000..=3999 => "Commander",
        4000..=7999 => "Captain",
        _ => "Fleet Admiral",
    }
}
