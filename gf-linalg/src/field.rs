//! Арифметический контракт статического элемента конечного поля.

use core::fmt::Debug;
use core::ops::{Add, Mul, Neg, Sub};

/// Операции, необходимые линейной алгебре над одним статическим полем.
///
/// Реализация должна соблюдать законы поля: нуль и единица различны,
/// `a + 0 == a`, `a * 1 == a`, `a - a == 0`, сложение и умножение
/// ассоциативны и коммутативны, умножение дистрибутивно относительно
/// сложения, а `-a` является противоположным элементом. Для ненулевого `a`
/// `a * a.inv() == 1`. Компилятор проверяет сигнатуры и наличие операторов,
/// но не доказывает эти математические законы.
///
/// Каждый реализующий тип представляет одно фиксированное поле. Его значения
/// уже должны быть допустимыми элементами этого поля. Параметры поля
/// проверяются крейтом поля и вызывающим кодом; этот трейт их не проверяет.
/// Для многочленного модуля вызывающий код должен выбрать неприводимый модуль,
/// чтобы операции действительно задавали поле.
///
/// Трейт предназначен для статических полей: `zero` и `one` не требуют
/// параметров времени выполнения. Метод `inv` вызывается только для ненулевого
/// элемента алгоритмами `gf-linalg`; его поведение для нуля не используется.
///
/// `Copy` позволяет брать небольшие элементы для вычислений без отдельного
/// контракта владения, `Eq` нужен для сравнений, а `Debug` — для диагностики.
/// Текстовое представление намеренно не входит в арифметический интерфейс.
pub trait FieldElement:
    Copy
    + Eq
    + Debug
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Neg<Output = Self>
{
    /// Возвращает нулевой элемент поля.
    fn zero() -> Self;

    /// Возвращает единичный элемент поля.
    fn one() -> Self;

    /// Возвращает мультипликативный обратный элемент.
    ///
    /// Линейные алгоритмы `gf-linalg` вызывают этот метод только для ненулевого
    /// значения. Поведение для нуля определяется конкретным типом поля.
    fn inv(self) -> Self;

    /// Возвращает `true`, если значение является нулём поля.
    fn is_zero(self) -> bool {
        self == Self::zero()
    }

    /// Возвращает элемент в степени `exponent`. Нулевая степень равна единице.
    fn pow(self, mut exponent: u32) -> Self {
        let mut base = self;
        let mut result = Self::one();
        while exponent != 0 {
            if exponent & 1 != 0 {
                result = result * base;
            }
            exponent >>= 1;
            base = base * base;
        }
        result
    }
}

/// Конечное поле с нумерацией элементов.
///
/// Кроме арифметики [`FieldElement`] контракт задаёт порядок поля `q` и биекцию
/// между элементами и числами `0..q`. Номер нуля поля должен быть равен `0`.
///
/// Реализации предоставлены для `gf2m::Gf<N, POLY>` и `gfpm::Gf<P, M, POLY>`.
pub trait EnumerableField: FieldElement {
    /// Порядок поля `q`.
    fn order() -> u128;

    /// Элемент с номером `index` или `None`, если `index >= q`.
    fn from_index(index: u64) -> Option<Self>;

    /// Номер элемента в диапазоне `0..q`.
    fn to_index(self) -> u64;
}

impl<const N: usize, const POLY: u32> FieldElement for gf2m::Gf<N, POLY> {
    fn zero() -> Self {
        gf2m::Gf::<N, POLY>::zero()
    }

    fn one() -> Self {
        gf2m::Gf::<N, POLY>::one()
    }

    fn inv(self) -> Self {
        gf2m::Gf::<N, POLY>::inv(self)
    }

    fn pow(self, exponent: u32) -> Self {
        gf2m::Gf::<N, POLY>::pow(self, exponent)
    }
}

impl<const P: u32, const M: usize, const POLY: u128> FieldElement for gfpm::Gf<P, M, POLY> {
    fn zero() -> Self {
        gfpm::Gf::<P, M, POLY>::zero()
    }

    fn one() -> Self {
        gfpm::Gf::<P, M, POLY>::one()
    }

    fn inv(self) -> Self {
        gfpm::Gf::<P, M, POLY>::inv(self)
    }

    fn pow(self, exponent: u32) -> Self {
        gfpm::Gf::<P, M, POLY>::pow(self, u64::from(exponent))
    }
}

impl<const N: usize, const POLY: u32> EnumerableField for gf2m::Gf<N, POLY> {
    fn order() -> u128 {
        Self::ORDER
    }

    fn from_index(index: u64) -> Option<Self> {
        gf2m::Gf::<N, POLY>::from_index(index)
    }

    fn to_index(self) -> u64 {
        gf2m::Gf::<N, POLY>::to_index(self)
    }
}

impl<const P: u32, const M: usize, const POLY: u128> EnumerableField for gfpm::Gf<P, M, POLY> {
    fn order() -> u128 {
        Self::ORDER
    }

    fn from_index(index: u64) -> Option<Self> {
        gfpm::Gf::<P, M, POLY>::from_index(index)
    }

    fn to_index(self) -> u64 {
        gfpm::Gf::<P, M, POLY>::to_index(self)
    }
}

#[cfg(test)]
mod tests {
    use super::EnumerableField;
    use gf2m::Gf256;
    use gfpm::{Gf13, Gf9};

    fn round_trip<F: EnumerableField>() {
        let q = F::order() as u64;
        for i in 0..q {
            let x = F::from_index(i).expect("index inside field");
            assert_eq!(x.to_index(), i);
        }
        assert_eq!(F::from_index(q), None);
        assert_eq!(F::from_index(0), Some(F::zero()));
    }

    #[test]
    fn indices_are_bijective() {
        round_trip::<Gf256>();
        round_trip::<Gf13>();
        round_trip::<Gf9>();
        assert_eq!(Gf256::order(), 256);
        assert_eq!(Gf9::order(), 9);
    }
}
