//! Disposable geometry and input samples. The product does not depend on this crate.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Block {
    pub name: String,
    pub x: i32,
    pub y: i32,
}

impl Block {
    pub fn drop_at(&mut self, x: f32, y: f32) {
        self.x = (x / 24.).round().max(0.) as i32;
        self.y = (y / 24.).round().max(0.) as i32;
    }
    pub fn port(&self, slot: i32) -> (i32, i32) {
        (self.x + slot * 2 + 1, self.y)
    }
}

#[test]
fn move_and_restore() {
    let original = Block {
        x: 3,
        y: 5,
        name: "日本語".into(),
    };
    let mut moved = original.clone();
    moved.drop_at(103., 144.);
    assert_eq!(moved.port(2), (9, 6));
    assert_eq!(moved.port(3), (11, 6));
    let undo = std::mem::replace(&mut moved, original.clone());
    assert_eq!(moved, original);
    let bytes = serde_json::to_vec(&undo).unwrap();
    assert_eq!(serde_json::from_slice::<Block>(&bytes).unwrap(), undo);
}

#[test]
fn box_and_selection() {
    fn minimum(count: [i32; 4], depth: [i32; 4]) -> (i32, i32) {
        let [top, bottom, left, right] = count;
        let [t, b, l, r] = depth;
        (
            (top.max(bottom) * 2).max(l + r + 6),
            t + b + (left.max(right) * 2).max(2),
        )
    }
    assert_eq!(minimum([48, 4, 2, 0], [5, 3, 4, 0]), (96, 12));
    let (width, height) = minimum([6, 6, 1, 1], [3; 4]);
    assert_eq!((width, height), (12, 8));
    let inside =
        |left: i32, top: i32| left >= 1 && top >= 2 && left + width <= 16 && top + height <= 12;
    assert!(inside(4, 4));
    assert!(!inside(5, 4));
    assert!(!inside(0, 4));
}
