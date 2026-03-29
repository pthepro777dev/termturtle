# termturtle

### Info
* **WINDOWS ONLY** (unfortunately)
* yea thats it its just a port of python turtle

### Usage
```rust
use termturtle::{Turtle, Speed};

fn main() {
    let mut t = Turtle::new(); 
    t.speed(Speed::Fast);
    t.set_color((255, 0, 150)); 

    for _ in 0..36 {
        t.forward(10.0);
        t.left(170.0);
    }
}
```