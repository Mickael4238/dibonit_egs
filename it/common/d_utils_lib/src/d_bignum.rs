use std::ops::{Add, Sub, Mul, Div, Rem, Neg};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DBInt {
    pub is_positive: bool,
    pub value: Vec<u64>,
}

// ==================== Helpers internes ====================

impl DBInt {
    pub fn from_u64(n: u64) -> Self {
        Self {
            is_positive: true,
            value: if n == 0 { vec![0] } else { vec![n] },
        }
    }

    pub fn is_zero(&self) -> bool {
        self.value.iter().all(|&v| v == 0)
    }

    /// Retourne true si |self| < |other|
    fn abs_lt(&self, other: &Self) -> bool {
        if self.value.len() != other.value.len() {
            return self.value.len() < other.value.len();
        }
        for (a, b) in self.value.iter().rev().zip(other.value.iter().rev()) {
            if a != b {
                return a < b;
            }
        }
        false
    }

    /// Retourne true si |self| <= |other|
    fn abs_le(&self, other: &Self) -> bool {
        self.abs_lt(other) || self.value == other.value
    }

    /// Comparaison complète (signe + valeur absolue)
    pub fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        if self.is_positive && !other.is_positive {
            return if self.is_zero() && other.is_zero() {
                std::cmp::Ordering::Equal
            } else {
                std::cmp::Ordering::Greater
            };
        }
        if !self.is_positive && other.is_positive {
            return if self.is_zero() && other.is_zero() {
                std::cmp::Ordering::Equal
            } else {
                std::cmp::Ordering::Less
            };
        }
        // Même signe
        match self.value.len().cmp(&other.value.len()) {
            std::cmp::Ordering::Equal => {
                for (a, b) in self.value.iter().rev().zip(other.value.iter().rev()) {
                    match a.cmp(b) {
                        std::cmp::Ordering::Equal => continue,
                        ord => {
                            if self.is_positive {
                                ord
                            } else {
                                ord.reverse()
                            }
                        }
                    }
                }
                std::cmp::Ordering::Equal
            }
            ord => {
                if self.is_positive {
                    ord
                } else {
                    ord.reverse()
                }
            }
        }
    }

    /// Addition de valeurs absolues : |a| + |b|
    fn abs_add(a: &[u64], b: &[u64]) -> Vec<u64> {
        let max_len = a.len().max(b.len());
        let mut result = vec![0u64; max_len + 1];
        let mut carry = 0u64;

        for i in 0..max_len {
            let ai = if i < a.len() { a[i] } else { 0 };
            let bi = if i < b.len() { b[i] } else { 0 };
            let (sum, c1) = ai.overflowing_add(bi);
            let (result_val, c2) = sum.overflowing_add(carry);
            result[i] = result_val;
            carry = c1 | c2;
        }
        result[max_len] = carry;

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// Soustraction de valeurs absolues : |a| - |b| (suppose a >= b >= 0)
    fn abs_sub(a: &[u64], b: &[u64]) -> Vec<u64> {
        let mut result = vec![0u64; a.len()];
        let mut borrow = 0u64;

        for i in 0..a.len() {
            let ai = a[i];
            let bi = if i < b.len() { b[i] } else { 0 };
            let (low, underflow) = ai.overflowing_sub(bi);
            let (result_val, borrow_next) = low.overflowing_sub(borrow);
            result[i] = result_val;
            borrow = if underflow || borrow_next { 1 } else { 0 };
        }

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// Multiplication de valeurs absolues
    fn abs_mul(a: &[u64], b: &[u64]) -> Vec<u64> {
        if a.iter().all(|&x| x == 0) || b.iter().all(|&x| x == 0) {
            return vec![0];
        }

        let mut result = vec![0u64; a.len() + b.len()];

        for (i, &ai) in a.iter().enumerate() {
            let mut carry = 0u128;
            for (j, &bj) in b.iter().enumerate() {
                let prod = (ai as u128) * (bj as u128) + (result[i + j] as u128) + carry;
                result[i + j] = prod as u64;
                carry = prod >> 64;
            }
            result[i + b.len()] = carry as u64;
        }

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// Division euclidienne de valeurs absolues : (quotient, reste) = |a| / |b|
    /// suppose b > 0
    fn abs_div_rem(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
        if b.iter().all(|&x| x == 0) {
            panic!("Division par zéro");
        }

        // Cas simple : a < b => quotient = 0, reste = a
        if Self::slice_abs_lt(a, b) {
            return (vec![0], a.to_vec());
        }

        // Algorithme de division long (base 2^64)
        let mut quotient = vec![0u64; a.len() - b.len() + 1];
        let mut remainder = a.to_vec();

        // Normalisation : on décale pour que le bit le plus significatif de b soit à 1
        let shift = b.last().unwrap().leading_zeros();
        let b_shifted = if shift > 0 {
            let mut shifted = vec![0u64; b.len() + 1];
            for (i, &val) in b.iter().enumerate() {
                shifted[i] = (val << shift) | (if i + 1 < b.len() {
                    b[i + 1] >> (64 - shift)
                } else {
                    0
                });
            }
            shifted[b.len()] = b.last().unwrap() >> (64 - shift);
            shifted
        } else {
            b.to_vec()
        };

        let mut rem_shifted = remainder.clone();
        if shift > 0 {
            for i in (1..rem_shifted.len()).rev() {
                rem_shifted[i] = (rem_shifted[i] << shift) | (rem_shifted[i - 1] >> (64 - shift));
            }
            rem_shifted[0] <<= shift;
            if remainder.len() < b.len() + 1 {
                rem_shifted.push(0);
            }
        }

        let b_len = b_shifted.len();
        for i in (0..=rem_shifted.len() - b_len).rev() {
            let high = if i + b_len < rem_shifted.len() {
                rem_shifted[i + b_len]
            } else {
                0
            };
            let mid = rem_shifted[i + b_len - 1];

            let mut q_hat = if high == 0 {
                mid / b_shifted[b_len - 1]
            } else {
                u64::MAX
            };
            let mut r_hat = mid.wrapping_mul(b_shifted[b_len - 1]);
            // Ajustement du quotient estimé
            while (q_hat as u128) * (b_shifted[b_len - 2] as u128) >
                ((high as u128) << 64 | (r_hat as u128 >> 64)) {
                q_hat -= 1;
            }

            // Soustraction : q_hat * b_shifted
            let mut product = vec![0u64; b_len + 1];
            let mut carry = 0u128;
            for (j, &bj) in b_shifted.iter().enumerate() {
                let prod = (q_hat as u128) * (bj as u128) + carry;
                product[j] = prod as u64;
                carry = prod >> 64;
            }
            product[b_len] = carry as u64;

            // On soustrait de rem_shifted[i..i+b_len+1]
            let mut borrow = 0u64;
            let start = i;
            for k in 0..=b_len {
                let idx = start + k;
                let val = if idx < rem_shifted.len() { rem_shifted[idx] } else { 0 };
                let prod_val = if k < product.len() { product[k] } else { 0 };
                let (low, underflow) = val.overflowing_sub(prod_val);
                let (result_val, borrow_next) = low.overflowing_sub(borrow);
                if idx < rem_shifted.len() {
                    rem_shifted[idx] = result_val;
                }
                borrow = if underflow || borrow_next { 1 } else { 0 };
            }

            // Si le résultat est négatif (borrow == 1), on ajoute b_shifted back
            if borrow == 1 {
                q_hat -= 1;
                let mut carry_add = 0u64;
                for k in 0..=b_len {
                    let idx = start + k;
                    let val = if idx < rem_shifted.len() { rem_shifted[idx] } else { 0 };
                    let bj = if k < b_shifted.len() { b_shifted[k] } else { 0 };
                    let (sum, c1) = val.overflowing_add(bj);
                    let (result_val, c2) = sum.overflowing_add(carry_add);
                    if idx < rem_shifted.len() {
                        rem_shifted[idx] = result_val;
                    }
                    carry_add = c1 | c2;
                }
            }

            quotient[i] = q_hat;
        }

        // Dénormalisation du reste
        let mut final_rem = if shift > 0 {
            let mut shifted = vec![0u64; rem_shifted.len()];
            for i in (1..shifted.len()).rev() {
                shifted[i - 1] = (shifted[i - 1] >> shift) | (shifted[i] << (64 - shift));
            }
            shifted[shifted.len() - 1] >>= shift;
            shifted
        } else {
            rem_shifted
        };

        while final_rem.len() > 1 && final_rem.last() == Some(&0) {
            final_rem.pop();
        }

        // Nettoyage quotient
        while quotient.len() > 1 && quotient.last() == Some(&0) {
            quotient.pop();
        }

        (quotient, final_rem)
    }

    /// Vérifie si a < b (valeurs absolues)
    fn slice_abs_lt(a: &[u64], b: &[u64]) -> bool {
        if a.len() != b.len() {
            return a.len() < b.len();
        }
        for (x, y) in a.iter().rev().zip(b.iter().rev()) {
            if x != y {
                return x < y;
            }
        }
        false
    }

    /// Vérifie si a <= b (valeurs absolues)
    fn slice_abs_le(a: &[u64], b: &[u64]) -> bool {
        a.len() < b.len() || (a.len() == b.len() && Self::slice_abs_le_eq(a, b))
    }

    fn slice_abs_le_eq(a: &[u64], b: &[u64]) -> bool {
        for (x, y) in a.iter().rev().zip(b.iter().rev()) {
            if x != y {
                return x < y;
            }
        }
        true
    }

    /// Décalage à gauche (multiplication par 2^n bits)
    fn abs_shl(bits: &[u64], shift_bits: u32) -> Vec<u64> {
        if shift_bits == 0 {
            return bits.to_vec();
        }
        let shift_chunks = (shift_bits / 64) as usize;
        let shift_inner = shift_bits % 64;
        let mut result = vec![0u64; bits.len() + shift_chunks + 1];

        for (i, &val) in bits.iter().enumerate() {
            let idx = i + shift_chunks;
            result[idx] = val << shift_inner;
            if shift_inner > 0 && idx + 1 < result.len() {
                result[idx + 1] |= val >> (64 - shift_inner);
            }
        }

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// Décalage à droite (division par 2^n bits)
    fn abs_shr(bits: &[u64], shift_bits: u32) -> Vec<u64> {
        if shift_bits == 0 {
            return bits.to_vec();
        }
        let shift_chunks = (shift_bits / 64) as usize;
        let shift_inner = shift_bits % 64;
        let src_start = shift_chunks.min(bits.len());
        let mut result = vec![0u64; bits.len() - src_start + 1];

        for (i, &val) in bits.iter().skip(src_start).enumerate() {
            result[i] = val >> shift_inner;
            if shift_inner > 0 && i + 1 < result.len() {
                result[i] |= bits[src_start + i + 1] << (64 - shift_inner);
            }
        }

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// Comptage des bits significatifs
    fn abs_bit_len(bits: &[u64]) -> u32 {
        if bits.is_empty() || bits.iter().all(|&x| x == 0) {
            return 0;
        }
        let last = *bits.last().unwrap();
        (bits.len() as u32 - 1) * 64 + last.leading_zeros().wrapping_neg()
    }

    /// Récupère le bit à la position `bit` (0 = LSB)
    fn abs_get_bit(bits: &[u64], bit: u32) -> bool {
        let chunk = (bit / 64) as usize;
        let inner = (bit % 64) as u32;
        if chunk >= bits.len() {
            return false;
        }
        (bits[chunk] & (1u64 << inner)) != 0
    }
}

// ==================== Display ====================

impl fmt::Display for DBInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_zero() {
            return write!(f, "0");
        }
        let sign = if self.is_positive { "" } else { "-" };
        write!(f, "{}", sign)?;
        for (i, chunk) in self.value.iter().enumerate().rev() {
            if i == self.value.len() - 1 {
                write!(f, "{}", chunk)?;
            } else {
                write!(f, "{:019}", chunk)?;
            }
        }
        Ok(())
    }
}

// ==================== Traits std::ops ====================

impl Add for DBInt {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        if self.is_positive == rhs.is_positive {
            DBInt {
                is_positive: self.is_positive,
                value: Self::abs_add(&self.value, &rhs.value),
            }
        } else {
            match self.cmp(&rhs) {
                std::cmp::Ordering::Equal => DBInt::from_u64(0),
                std::cmp::Ordering::Greater => DBInt {
                    is_positive: self.is_positive,
                    value: Self::abs_sub(&self.value, &rhs.value),
                },
                std::cmp::Ordering::Less => DBInt {
                    is_positive: rhs.is_positive,
                    value: Self::abs_sub(&rhs.value, &self.value),
                },
            }
        }
    }
}

impl Sub for DBInt {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self + (-rhs)
    }
}

impl Mul for DBInt {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        DBInt {
            is_positive: self.is_positive == rhs.is_positive,
            value: Self::abs_mul(&self.value, &rhs.value),
        }
    }
}

impl Neg for DBInt {
    type Output = Self;
    fn neg(self) -> Self {
        DBInt {
            is_positive: !self.is_positive,
            value: self.value,
        }
    }
}

impl Div for DBInt {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        if rhs.is_zero() {
            panic!("Division par zéro");
        }
        let (q_val, _) = Self::abs_div_rem(&self.value, &rhs.value);
        DBInt {
            is_positive: self.is_positive == rhs.is_positive,
            value: q_val,
        }
    }
}

impl Rem for DBInt {
    type Output = Self;
    fn rem(self, rhs: Self) -> Self {
        if rhs.is_zero() {
            panic!("Modulo par zéro");
        }
        let (_, r_val) = Self::abs_div_rem(&self.value, &rhs.value);
        DBInt {
            is_positive: self.is_positive, // le reste garde le signe du dividende
            value: r_val,
        }
    }
}

// ==================== Fonctions avancées ====================

impl DBInt {
    /// mod_pow(base, exp, modulus) => (base^exp) mod modulus
    /// Utilise l'exponentiation rapide (square-and-multiply)
    pub fn mod_pow(base: DBInt, mut exp: DBInt, modulus: DBInt) -> DBInt {
        if modulus.is_zero() {
            panic!("mod_pow: modulus ne peut pas être zéro");
        }
        if modulus.value == vec![1] || modulus.value == vec![0, 1] {
            return DBInt::from_u64(0);
        }

        let mut base = base % modulus.clone();
        if !base.is_positive {
            base = base + modulus;
        }
        let mut result = DBInt::from_u64(1);
        let two = DBInt::from_u64(2);

        while !exp.is_zero() {
            // Si le bit LSB de exp est 1
            if DBInt::abs_get_bit(&exp.value, 0) {
                result = (result * base) % modulus.clone();
            }
            exp = exp >> 1; // division par 2
            if !exp.is_zero() {
                base = (base * base) % modulus.clone();
            }
        }

        result
    }

    /// Décalage à droite de 1 bit (division euclidienne par 2)
    fn abs_div2(bits: &[u64]) -> Vec<u64> {
        let mut result = vec![0u64; bits.len()];
        let mut remainder = 0u64;

        for i in (0..bits.len()).rev() {
            let val = bits[i];
            let high = remainder << 63;
            remainder = val & 1;
            result[i] = (val >> 1) | high;
        }

        while result.len() > 1 && result.last() == Some(&0) {
            result.pop();
        }
        result
    }

    /// extended_gcd(a, b) -> (gcd, u, v) tel que a*u + b*v = gcd(a,b)
    /// Utilise l'algorithme d'Euclide étendu sur les valeurs absolues,
    /// puis ajuste les signes.
    pub fn extended_gcd(a: DBInt, b: DBInt) -> (DBInt, DBInt, DBInt) {
        if a.is_zero() && b.is_zero() {
            return (DBInt::from_u64(0), DBInt::from_u64(0), DBInt::from_u64(0));
        }

        let mut old_r = a.value.clone();
        let mut r = b.value.clone();
        let mut old_u = DBInt::from_u64(1);
        let mut u = DBInt::from_u64(0);
        let mut old_v = DBInt::from_u64(0);
        let mut v = DBInt::from_u64(1);

        let zero = DBInt::from_u64(0);
        let two = DBInt::from_u64(2);

        // Correction : on crée un DBInt temporaire pour le test
        while {
            let current_r = DBInt {
                is_positive: true,
                value: r.clone(),
            };
            !current_r.is_zero()
        } {
            let dividend = DBInt {
                is_positive: true,
                value: old_r.clone(),
            };
            let divisor = DBInt {
                is_positive: true,
                value: r.clone(),
            };
            let quotient = dividend / divisor;
            let quotient_val = quotient.value;

            let temp_r = DBInt {
                is_positive: true,
                value: old_r.clone(),
            } - DBInt {
                is_positive: true,
                value: quotient_val.clone(),
            } * DBInt {
                is_positive: true,
                value: r.clone(),
            };
            old_r = r.clone();
            r = temp_r.value;

            let temp_u = old_u.clone() - quotient * u.clone();
            old_u = u.clone();
            u = temp_u;

            let temp_v = old_v.clone() - quotient * v.clone();
            old_v = v.clone();
            v = temp_v;
        }

        let gcd = DBInt {
            is_positive: true,
            value: old_r,
        };

        let a_sign = a.is_positive;
        let b_sign = b.is_positive;

        let mut u_final = u;
        let mut v_final = v;

        if !a_sign {
            u_final = -u_final;
        }
        if !b_sign {
            v_final = -v_final;
        }

        (gcd, u_final, v_final)
    }
}

    #[cfg(test)]
mod tests {
    use super::*;

    // ==================== Helpers ====================

    /// Crée un DBInt à partir de deux u64 : [low, high]
    fn from_two(low: u64, high: u64) -> DBInt {
        if high == 0 {
            DBInt::from_u64(low)
        } else {
            DBInt {
                is_positive: true,
                value: vec![low, high],
            }
        }
    }

    /// Crée un DBInt négatif à partir de deux u64
    fn from_two_neg(low: u64, high: u64) -> DBInt {
        if high == 0 {
            DBInt {
                is_positive: false,
                value: vec![low],
            }
        } else {
            DBInt {
                is_positive: false,
                value: vec![low, high],
            }
        }
    }

    /// Vérifie qu'un DBInt est égal à un u64 (si le nombre tient dans un u64)
    fn assert_eq_u64(db: &DBInt, expected: u64) {
        assert_eq!(db.value.len(), 1);
        assert_eq!(db.value[0], expected);
        assert_eq!(db.is_positive, true);
    }

    /// Vérifie que a*u + b*v == gcd (pour extended_gcd)
    fn verify_bezout(a: &DBInt, b: &DBInt, gcd: &DBInt, u: &DBInt, v: &DBInt) {
        let lhs = a.clone() * u.clone() + b.clone() * v.clone();
        assert_eq!(lhs, *gcd, "Bezout failed: {}*{} + {}*{} != {}", a, u, b, v, gcd);
    }

    // ==================== ADD ====================

    #[test]
    fn test_add_same_sign_large() {
        // 0xFFFF_FFFF_FFFF_FFFF + 0x0000_0001_0000_0000 = 0x1_0000_0000_0000_0000
        let a = from_two(0xFFFF_FFFF_FFFF_FFFF, 0);
        let b = from_two(0, 1);
        let result = a + b;
        assert_eq!(result.is_positive, true);
        assert_eq!(result.value.len(), 2);
        assert_eq!(result.value[0], 0);
        assert_eq!(result.value[1], 1);
    }

    #[test]
    fn test_add_different_signs() {
        // 0x1_0000_0000_0000_0000 - 0xFFFF_FFFF_FFFF_FFFF = 1
        let a = from_two(0, 1);
        let b = from_two_neg(0xFFFF_FFFF_FFFF_FFFF, 0);
        let result = a + b; // a - |b|
        assert_eq_u64(&result, 1);
    }

    #[test]
    fn test_add_zero() {
        let a = from_two(42, 100);
        let b = DBInt::from_u64(0);
        assert_eq!(a + b, a);
        assert_eq!(b + a, a);
    }

    #[test]
    fn test_add_overflow_three_chunks() {
        // Deux nombres de 2 chunks dont la somme nécessite 3 chunks
        let a = from_two(u64::MAX, u64::MAX);
        let b = from_two(1, 1);
        let result = a + b;
        assert_eq!(result.value.len(), 3);
        assert_eq!(result.value[0], 0);
        assert_eq!(result.value[1], 0);
        assert_eq!(result.value[2], 1);
    }

    // ==================== SUB ====================

    #[test]
    fn test_sub_result_positive() {
        // 0x2_0000_0000_0000_0000 - 0x1_FFFF_FFFF_FFFF_FFFF = 1
        let a = from_two(0, 2);
        let b = from_two(0xFFFF_FFFF_FFFF_FFFF, 1);
        let result = a - b;
        assert_eq_u64(&result, 1);
    }

    #[test]
    fn test_sub_result_negative() {
        // 5 - 10 = -5
        let a = from_two(5, 0);
        let b = from_two(10, 0);
        let result = a - b;
        assert_eq!(result.is_positive, false);
        assert_eq_u64(&result.abs_result(), 5);
    }

    #[test]
    fn test_sub_zero() {
        let a = from_two(42, 100);
        let b = DBInt::from_u64(0);
        assert_eq!(a - b, a);
    }

    #[test]
    fn test_sub_self() {
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        assert_eq!(a - a, DBInt::from_u64(0));
    }

    // ==================== MUL ====================

    #[test]
    fn test_mul_simple() {
        // 0xFFFF_FFFF * 0xFFFF_FFFF = 0xFFFE_0000_0000_0001
        let a = from_two(0xFFFF_FFFF, 0);
        let b = from_two(0xFFFF_FFFF, 0);
        let result = a * b;
        assert_eq!(result.value.len(), 2);
        assert_eq!(result.value[0], 0x0000_0001);
        assert_eq!(result.value[1], 0xFFFE_FFFF);
    }

    #[test]
    fn test_mul_with_carry_across_chunks() {
        // 0x1_0000_0000_0000_0000 * 2 = 0x2_0000_0000_0000_0000
        let a = from_two(0, 1);
        let b = from_two(2, 0);
        let result = a * b;
        assert_eq!(result.value.len(), 2);
        assert_eq!(result.value[0], 0);
        assert_eq!(result.value[1], 2);
    }

    #[test]
    fn test_mul_by_zero() {
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        let result = a * DBInt::from_u64(0);
        assert_eq_u64(&result, 0);
    }

    #[test]
    fn test_mul_by_one() {
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        let result = a * DBInt::from_u64(1);
        assert_eq!(result, a);
    }

    #[test]
    fn test_mul_negative_signs() {
        // (-5) * (-7) = 35
        let a = from_two_neg(5, 0);
        let b = from_two_neg(7, 0);
        let result = a * b;
        assert_eq!(result.is_positive, true);
        assert_eq_u64(&result, 35);
    }

    #[test]
    fn test_mul_negative_positive() {
        // (-5) * 7 = -35
        let a = from_two_neg(5, 0);
        let b = from_two(7, 0);
        let result = a * b;
        assert_eq!(result.is_positive, false);
        assert_eq_u64(&result, 35);
    }

    #[test]
    fn test_mul_large_two_chunks() {
        // (2^64 + 1) * (2^64 + 1) = 2^128 + 2^65 + 1
        let a = from_two(1, 1);
        let b = from_two(1, 1);
        let result = a * b;
        assert_eq!(result.value.len(), 3);
        assert_eq!(result.value[0], 1);   // 2^0
        assert_eq!(result.value[1], 2);   // 2^64 * 2 = 2^65
        assert_eq!(result.value[2], 1);   // 2^128
    }

    // ==================== DIV ====================

    #[test]
    fn test_div_exact() {
        // (2^65) / 2 = 2^64
        let a = from_two(0, 2);
        let b = from_two(2, 0);
        let result = a / b;
        assert_eq_u64(&result, 1);
    }

    #[test]
    fn test_div_with_remainder() {
        // 10 / 3 = 3
        let a = from_two(10, 0);
        let b = from_two(3, 0);
        let result = a / b;
        assert_eq_u64(&result, 3);
    }

    #[test]
    fn test_div_cross_chunk() {
        // (2^64 + 10) / (2^32 + 1) ≈ 2^32 - 1 avec reste
        let a = from_two(10, 1);
        let b = from_two(1, 0x1_0000);
        let result = a / b;
        // 2^64 + 10 = (2^32 + 1) * (2^32 - 1) + 11
        // Donc quotient = 2^32 - 1 = 0xFFFF_FFFF
        assert_eq_u64(&result, 0xFFFF_FFFF);
    }

    #[test]
    fn test_div_by_one() {
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        let result = a / DBInt::from_u64(1);
        assert_eq!(result, a);
    }

    #[test]
    fn test_div_result_smaller() {
        // Petit / Grand = 0
        let a = from_two(5, 0);
        let b = from_two(0, 1000);
        let result = a / b;
        assert_eq_u64(&result, 0);
    }

    // ==================== REM ====================

    #[test]
    fn test_rem_basic() {
        // 10 % 3 = 1
        let a = from_two(10, 0);
        let b = from_two(3, 0);
        let result = a % b;
        assert_eq_u64(&result, 1);
    }

    #[test]
    fn test_rem_exact() {
        // 12 % 4 = 0
        let a = from_two(12, 0);
        let b = from_two(4, 0);
        let result = a % b;
        assert_eq_u64(&result, 0);
    }

    #[test]
    fn test_rem_cross_chunk() {
        // (2^64 + 10) % (2^32 + 1) = 11 - 1 = 10 ? Vérifions :
        // 2^64 + 10 = q*(2^32+1) + r
        // q = 2^32 - 1, r = 11
        let a = from_two(10, 1);
        let b = from_two(1, 0x1_0000);
        let result = a % b;
        assert_eq_u64(&result, 11);
    }

    #[test]
    fn test_rem_negative_dividend() {
        // -10 % 3 = -1 (reste garde signe du dividende)
        let a = from_two_neg(10, 0);
        let b = from_two(3, 0);
        let result = a % b;
        assert_eq!(result.is_positive, false);
        assert_eq_u64(&result, 1);
    }

    // ==================== MOD_POW ====================

    #[test]
    fn test_mod_pow_exp_zero() {
        // base^0 mod m = 1
        let result = DBInt::mod_pow(
            from_two(999, 999),
            DBInt::from_u64(0),
            from_two(7, 0),
        );
        assert_eq_u64(&result, 1);
    }

    #[test]
    fn test_mod_pow_exp_one() {
        // base^1 mod m = base mod m
        let base = from_two(100, 200);
        let modulus = from_two(7, 0);
        let result = DBInt::mod_pow(base.clone(), DBInt::from_u64(1), modulus.clone());
        let expected = base % modulus;
        assert_eq!(result, expected);
    }

    #[test]
    fn test_mod_pow_small() {
        // 3^10 mod 7
        // 3^1=3, 3^2=2, 3^4=4, 3^8=2, 3^10=3^8*3^2=2*2=4
        let result = DBInt::mod_pow(
            from_two(3, 0),
            from_two(10, 0),
            from_two(7, 0),
        );
        assert_eq_u64(&result, 4);
    }

    #[test]
    fn test_mod_pow_large_base() {
        // (2^64 + 3)^2 mod (2^64 + 7)
        // = (2^128 + 6*2^64 + 9) mod (2^64 + 7)
        // Par réduction : 2^64 ≡ -7 mod (2^64+7)
        // Donc 2^128 ≡ 49, 6*2^64 ≡ -42
        // Résultat ≡ 49 - 42 + 9 = 16
        let base = from_two(3, 1);
        let exp = from_two(2, 0);
        let modulus = from_two(7, 1);
        let result = DBInt::mod_pow(base, exp, modulus);
        assert_eq_u64(&result, 16);
    }

    #[test]
    fn test_mod_pow_fermat() {
        // Petit théorème de Fermat : 2^(p-1) ≡ 1 mod p pour p=13
        let result = DBInt::mod_pow(
            from_two(2, 0),
            from_two(12, 0),
            from_two(13, 0),
        );
        assert_eq_u64(&result, 1);
    }

    // ==================== EXTENDED_GCD ====================

    #[test]
    fn test_extended_gcd_basic() {
        let (gcd, u, v) = DBInt::extended_gcd(
            from_two(35, 0),
            from_two(15, 0),
        );
        assert_eq_u64(&gcd, 5);
        verify_bezout(&from_two(35, 0), &from_two(15, 0), &gcd, &u, &v);
    }

    #[test]
    fn test_extended_gcd_coprime() {
        let (gcd, u, v) = DBInt::extended_gcd(
            from_two(17, 0),
            from_two(13, 0),
        );
        assert_eq_u64(&gcd, 1);
        verify_bezout(&from_two(17, 0), &from_two(13, 0), &gcd, &u, &v);
    }

    #[test]
    fn test_extended_gcd_large_two_chunks() {
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        let b = from_two(0x1111_1111_1111_1111, 0x2222_2222_2222_2222);
        let (gcd, u, v) = DBInt::extended_gcd(a.clone(), b.clone());
        verify_bezout(&a, &b, &gcd, &u, &v);
        // Le GCD doit être positif
        assert!(gcd.is_positive);
    }

    #[test]
    fn test_extended_gcd_one_is_zero() {
        let (gcd, u, v) = DBInt::extended_gcd(
            from_two(42, 0),
            DBInt::from_u64(0),
        );
        assert_eq_u64(&gcd, 42);
        // 42 * 1 + 0 * v = 42 => u doit être 1
        assert_eq_u64(&u, 1);
    }

    #[test]
    fn test_extended_gcd_negative_a() {
        let a = from_two_neg(35, 0);
        let b = from_two(15, 0);
        let (gcd, u, v) = DBInt::extended_gcd(a.clone(), b.clone());
        assert_eq_u64(&gcd, 5);
        verify_bezout(&a, &b, &gcd, &u, &v);
    }

    #[test]
    fn test_extended_gcd_both_negative() {
        let a = from_two_neg(35, 0);
        let b = from_two_neg(15, 0);
        let (gcd, u, v) = DBInt::extended_gcd(a.clone(), b.clone());
        assert_eq_u64(&gcd, 5);
        verify_bezout(&a, &b, &gcd, &u, &v);
    }

    #[test]
    fn test_extended_gcd_equal_values() {
        let a = from_two(42, 0);
        let (gcd, u, v) = DBInt::extended_gcd(a.clone(), a.clone());
        assert_eq_u64(&gcd, 42);
        // 42 * 1 + 42 * 0 = 42
        verify_bezout(&a, &a, &gcd, &u, &v);
    }

    // ==================== NEG ====================

    #[test]
    fn test_neg_positive() {
        let a = from_two(42, 100);
        let neg = -a.clone();
        assert_eq!(neg.is_positive, false);
        assert_eq!(neg.value, a.value);
    }

    #[test]
    fn test_neg_negative() {
        let a = from_two_neg(42, 100);
        let neg = -a.clone();
        assert_eq!(neg.is_positive, true);
        assert_eq!(neg.value, a.value);
    }

    #[test]
    fn test_neg_zero() {
        let zero = DBInt::from_u64(0);
        let neg = -zero;
        assert!(neg.is_zero());
    }

    // ==================== COMPOSÉ ====================

    #[test]
    fn test_div_rem_identity() {
        // a = (a / b) * b + (a % b)
        let a = from_two(0x1234_5678_9ABC_DEF0, 0xFEDC_BA98_7654_3210);
        let b = from_two(0x1111_1111_1111_1111, 0x2222_2222_2222_2222);
        let q = a.clone() / b.clone();
        let r = a.clone() % b.clone();
        let reconstructed = q * b.clone() + r;
        assert_eq!(reconstructed, a);
    }

    #[test]
    fn test_mod_pow_inverse() {
        // Si a et m sont premiers entre eux, a^(φ(m)-1) ≡ a^-1 mod m
        // Pour m=7 (premier), φ(7)=6, donc a^5 ≡ a^-1 mod 7
        // 3 * 3^5 ≡ 1 mod 7
        let inv = DBInt::mod_pow(
            from_two(3, 0),
            from_two(5, 0),
            from_two(7, 0),
        );
        let result = (from_two(3, 0) * inv) % from_two(7, 0);
        assert_eq_u64(&result, 1);
    }
}
