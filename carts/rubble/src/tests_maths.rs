//! The sines and powers of the cart, for the tests: a computer's own differ from
//! them in the last bit, and a run that was played here would go another way in
//! the cart. These take the place of the C library's.

macro_rules! ours {
    ($($name:ident($($a:ident),*))*) => { $(
        #[no_mangle]
        extern "C" fn $name($($a: f32),*) -> f32 {
            libm::$name($($a),*)
        }
    )* };
}

ours! {
    sinf(x) cosf(x) tanf(x) asinf(x) acosf(x) atanf(x) atan2f(y, x) hypotf(x, y)
    expf(x) exp2f(x) logf(x) log2f(x) log10f(x) powf(x, y)
}

/// Some compilers make one call of a sine and a cosine.
#[no_mangle]
unsafe extern "C" fn sincosf(x: f32, s: *mut f32, c: *mut f32) {
    (*s, *c) = (libm::sinf(x), libm::cosf(x));
}

#[test]
fn the_maths_is_that_of_the_cart() {
    use std::hint::black_box as b;
    for k in 0..20_000 {
        let x = b(k as f32 * 0.0137 - 90.0);
        assert_eq!((x.sin(), x.cos(), x.sin_cos()), (libm::sinf(x), libm::cosf(x), (libm::sinf(x), libm::cosf(x))));
        assert_eq!((x.atan2(b(3.7)), x.hypot(b(8.1))), (libm::atan2f(x, 3.7), libm::hypotf(x, 8.1)));
        assert_eq!((x.abs().powf(b(0.37)), (x / 9.0).exp()), (libm::powf(x.abs(), 0.37), libm::expf(x / 9.0)));
    }
}
