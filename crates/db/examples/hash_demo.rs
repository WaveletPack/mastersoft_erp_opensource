//! Prints an Argon2id hash for the demo password, used in `seed/demo.sql`.
//! Run with: cargo run -p campus-db --example hash_demo

fn main() {
    use argon2::password_hash::SaltString;
    use argon2::{Argon2, PasswordHasher};
    let salt = SaltString::encode_b64(b"campusrs-demo-s").expect("salt");
    let hash = Argon2::default()
        .hash_password(b"Campus@123", &salt)
        .expect("hash");
    println!("{hash}");
}
