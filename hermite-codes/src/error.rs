//! Ошибки эрмитовых кодов.

use core::fmt;

use coding_core::SizeError;
use gf_linalg::LinalgError;

use crate::PolynomialError;

/// Ошибка настройки или выполнения операции эрмитова кода.
#[derive(Debug, PartialEq, Eq)]
pub enum HermiteError {
    /// Порядок поля не поддерживается при построении эрмитова кода.
    UnsupportedFieldOrder {
        /// Порядок поля.
        order: u128,
    },
    /// Нумерация элементов или построенный набор аффинных точек некорректны.
    InvalidFieldEnumeration,
    /// Граница полюсного порядка находится вне диапазона `min..max_exclusive`.
    InvalidPoleOrder {
        /// Переданная граница полюсного порядка.
        m: u32,
        /// Наименьшая допустимая граница.
        min: u32,
        /// Исключённая верхняя граница.
        max_exclusive: u32,
    },
    /// Длина сообщения не равна размерности кода.
    MessageLengthMismatch {
        /// Ожидаемое число символов.
        expected: usize,
        /// Фактическое число символов.
        actual: usize,
    },
    /// Символ входного блока не представлен корректным элементом поля.
    InvalidFieldElement {
        /// Позиция символа, начиная с нуля.
        index: usize,
    },
    /// Длина принятого слова не совпадает с длиной кода.
    WordLengthMismatch {
        /// Ожидаемое число символов.
        expected: usize,
        /// Фактическое число символов.
        actual: usize,
    },
    /// Ошибка проверки размера сообщения.
    MessageSize(SizeError),
    /// Ошибка полиномиальной арифметики.
    Polynomial(PolynomialError),
    /// Ошибка линейной алгебры.
    LinearAlgebra(LinalgError),
}

impl fmt::Display for HermiteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFieldOrder { order } => {
                write!(f, "неподдерживаемый порядок поля: {order}")
            }
            Self::InvalidFieldEnumeration => f.write_str("некорректное перечисление точек кривой"),
            Self::InvalidPoleOrder {
                m,
                min,
                max_exclusive,
            } => write!(f, "граница m = {m} вне диапазона {min}..{max_exclusive}"),
            Self::MessageLengthMismatch { expected, actual } => {
                write!(f, "ожидалось {expected} символов, получено {actual}")
            }
            Self::InvalidFieldElement { index } => {
                write!(f, "некорректный элемент поля на позиции {index}")
            }
            Self::WordLengthMismatch { expected, actual } => {
                write!(f, "ожидалось слово длины {expected}, получено {actual}")
            }
            Self::MessageSize(SizeError::MessageTooLong { actual }) => {
                write!(f, "превышен предел размера сообщения: {actual} байт")
            }
            Self::MessageSize(SizeError::Overflow) => {
                f.write_str("переполнение при вычислении размера сообщения")
            }
            Self::Polynomial(source) => source.fmt(f),
            Self::LinearAlgebra(source) => source.fmt(f),
        }
    }
}

impl std::error::Error for HermiteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Polynomial(source) => Some(source),
            Self::LinearAlgebra(source) => Some(source),
            _ => None,
        }
    }
}

impl From<SizeError> for HermiteError {
    fn from(source: SizeError) -> Self {
        Self::MessageSize(source)
    }
}

impl From<PolynomialError> for HermiteError {
    fn from(source: PolynomialError) -> Self {
        Self::Polynomial(source)
    }
}

impl From<LinalgError> for HermiteError {
    fn from(source: LinalgError) -> Self {
        Self::LinearAlgebra(source)
    }
}
