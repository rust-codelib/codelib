//! Кодирование вычислением значений многочлена сообщения.

use coding_core::{Codeword, Encoder, Observer};
use gf_linalg::EnumerableField;

use crate::configurator::validate_symbols;
use crate::{BivariatePolynomial, HermiteCode, HermiteError};

/// Кодирует коэффициенты в порядке [`HermiteCode::message_basis`].
///
/// Возвращает значения многочлена в порядке [`HermiteCode::points`].
/// Событий кодирования нет.
impl<'a, F: EnumerableField> Encoder<&'a [F]> for HermiteCode<F> {
    type Output = Codeword<Vec<F>>;
    type Error = HermiteError;
    type Event = ();

    fn encode(
        &mut self,
        message: &'a [F],
        _observer: &mut dyn Observer<()>,
    ) -> Result<Self::Output, Self::Error> {
        let expected = self.message_len();
        if message.len() != expected {
            return Err(HermiteError::MessageLengthMismatch {
                expected,
                actual: message.len(),
            });
        }
        validate_symbols(message)?;

        let polynomial = BivariatePolynomial::try_from_terms(
            self.message_basis()
                .iter()
                .copied()
                .zip(message.iter().copied()),
        )?;
        let word = self
            .points()
            .iter()
            .map(|&(x, y)| polynomial.evaluate(x, y))
            .collect();
        Ok(Codeword(word))
    }
}
