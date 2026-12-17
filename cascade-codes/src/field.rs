//! Контракт поля, над которым строится каскадный код.

use gf_linalg::FieldElement;

/// Нумерация задаёт точки матрицы Вандермонда (узел `i` получает точку с номером `i`)
/// и упаковку байтов в символы.
pub use gf_linalg::EnumerableField as CodeField;

/// `(-1)^neg · value`.
pub(crate) fn signed<F: FieldElement>(neg: bool, value: F) -> F {
    if neg {
        -value
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gf2m::Gf256;
    use gfpm::Gf13;

    #[test]
    fn signed_negates() {
        let x = Gf13::new(5);
        assert_eq!(signed(true, x), Gf13::new(8));
        assert_eq!(signed(false, x), x);
        // В характеристике 2 знак исчезает.
        let y = Gf256::new(7);
        assert_eq!(signed(true, y), y);
    }
}
