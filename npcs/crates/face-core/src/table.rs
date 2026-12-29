//! Tables whose keys are a few small numbers, looked up millions of times:
//! nobody chooses them to collide.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

pub type Table<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

#[derive(Clone, Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        let (numbers, rest) = bytes.as_chunks::<4>();
        for &number in numbers {
            self.write_u32(u32::from_ne_bytes(number));
        }
        for &byte in rest {
            self.write_u32(u32::from(byte));
        }
    }

    fn write_u32(&mut self, value: u32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(value)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    /// The length of a key, which is that of all others.
    fn write_usize(&mut self, value: usize) {
        self.write_u32(value as u32);
    }

    fn finish(&self) -> u64 {
        // The table takes the lowest bits, which mix least.
        self.0 ^ (self.0 >> 32)
    }
}
