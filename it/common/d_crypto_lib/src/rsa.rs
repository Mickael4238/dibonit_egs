use getrandom;
//use num_bigint::{BigInt, BigUint, Sign};
//use num_integer::Integer;
//use num_traits::{One, Zero};


type BigNum = u64; // for Now : BigNum cannot be bigger than u64
type PrimeNum = BigNum; // BigInt num-bigint lib to use? or maybe make a custom?
type BigNumExtended = i128; // used to make sure not to overflow BigNum while math calculations (and make it possible negative)
type PrimeSize = u16;
//type ExpoNUm = u32;
type MrIter = u32;
type Message = BigNum;
type Signature = Message;
#[derive(Debug, Clone, Copy)]
pub struct RsaAlgoHandler {
    /// which rsa norm to apply? 2048? others?
    norm_number : u16,
    nb_iter_mr: MrIter,
    signature_algo : SignatureAlgo,
    crypto_algo : CryptoAlgo,
}
pub struct RsaCrypto{
    distant_public_key : RsaPublicKey,
    local_private_key : RsaPrivateKey,
    algo_handler : RsaAlgoHandler,
}
#[derive(Debug)]
pub struct RsaPrivateKey{
    p : PrimeNum,   // random ;  (max size)² = size_of<PrimeNum>()
    q : PrimeNum,   // random ;  (max size)² = size_of<PrimeNum>()
    n : BigNum,   // p*q
    d : BigNum,    // e × d ≡ 1 (mod φ(n))
}
#[derive(Debug)]
pub struct RsaPublicKey{
    n : PrimeNum,   // p*q
    e : BigNum,    // exponent (chosen), should be high for example 65537
}
impl RsaCrypto {
    pub fn generate_keys(algo_handler : &RsaAlgoHandler) -> Option<(RsaPrivateKey,RsaPublicKey)> {
        if !RsaCrypto::validate_rsa_norm(algo_handler.norm_number) { return None; }
        let mut keys = RsaCrypto::generate_keys_iter(algo_handler);
        while keys.is_none() {
            keys = RsaCrypto::generate_keys_iter(algo_handler);
        }
        keys
    }
    pub fn generate_keys_iter(algo_handler : &RsaAlgoHandler) -> Option<(RsaPrivateKey,RsaPublicKey)> {
        if !RsaCrypto::validate_rsa_norm(algo_handler.norm_number) { return None; }
        let prime_size = algo_handler.norm_number / 2; //todo check if that's exact
        let p = PrimeNum::generate_prime(prime_size) as PrimeNum;
        let q = PrimeNum::generate_prime(prime_size) as PrimeNum;
        if let Some ( n) = RsaCrypto::compute_and_check_n(p,q,algo_handler){
            let phi_n = RsaCrypto::euler_phi_n(p,q);
            let phi_n = RsaCrypto::carmichael_n(p,q);
            let e = RsaCrypto::choose_public_exposant();
            println!("p: {}, q: {}, n: {}, e: {}, phi_n: {}",p,q,n, e, phi_n);
            if let Some(d) = RsaCrypto::calculate_check_private_exposant(e,n,phi_n){
                let priv_k = RsaPrivateKey { p, q,n, d, };
                let pub_k = RsaPublicKey { n, e, };
                Some(( priv_k,pub_k ))
            } else { None }
        } else { None }
    }
    pub fn encrypt_sign(&self, message: Message) -> Option<(Signature,Message)> {
        if self.validate_rsa_message(&message) {
            let encrypted = self.algo_handler.crypto_algo.encrypt(message, &self.distant_public_key);
            let signature = self.algo_handler.signature_algo.calcul_signature(&encrypted, &self.local_private_key);
            Some((signature, encrypted))
        }else { None }
    }
    pub fn decrypt_when_sign_valid(&self, signature : Signature, encrypted: Message) -> Message {
        if self.algo_handler.signature_algo.check_signature(signature,&encrypted, &self.distant_public_key) {
            self.algo_handler.crypto_algo.decrypt(encrypted,&self.local_private_key)
        }else{0 as Message}
    }
    fn validate_rsa_message(&self,message :&Message) -> bool {
        *message <= self.algo_handler.norm_number as BigNum
    }
    fn compute_and_check_n(p : PrimeNum,q:PrimeNum, algo_handler : &RsaAlgoHandler) -> Option<BigNum>{
        if (p==q) {return None}
        let n = p * q;
        if size_of_val(&n) < algo_handler.norm_number as usize{
            Some(n)
        }else { None }
    }
    fn euler_phi_n(p : PrimeNum,q:PrimeNum) -> BigNum {
        (p - 1) * (q - 1) as BigNum
    }//PKCS#1 v1.5 / v2.0
    fn carmichael_n(p : PrimeNum,q:PrimeNum) -> BigNum {
        // smaller -> faster (as safe as euler while making sure the exponent is big enough)
        //PKCS#1 v2.1+, FIPS 186-4 / 186-5
        let (gcd,_,_) = BigNum::d_extended_gcd(p,q);
        (((p-1)/gcd) * (q-1)) as BigNum

    }
    fn validate_rsa_norm(rsa_norm: PrimeSize) -> bool {
        // rsa norm is even, and should be lower than X
        // for now X is 32 so the prime numbers (and their multiplications) fit into u64.
        // it will be later changed to 4096 and later even more... to respect the crypto recommendations
        rsa_norm <= 64 && rsa_norm % 2 == 0 // 4096
    }

    fn choose_public_exposant() -> BigNum {
        //todo!(65537)
        7
    }


    fn calculate_check_private_exposant(e : BigNum,n: BigNum, phi_n : BigNum) -> Option<PrimeNum> {
        if e <= 1 || phi_n <= 1 || n <= phi_n {
            return None;                // Err("Invalid RSA parameters.");
        }
        let (gcd,d,_) = BigNum::d_extended_gcd(e,phi_n); // modular inverse -> Option<BigInt>  e.modinv(&phi_n)

        // TEST BEGIN
        /*let e2 = e.as_ext();
        let p2 = phi_n.as_ext();
        println!("e {}, e2 {}, p {}, p2 {}", e, e2, phi_n, p2);
        let ext_gc= e2.extended_gcd(&p2); // modular inverse -> Option<BigInt>  e.modinv(&phi_n)
        let (gcd,x,_) = (ext_gc.gcd,ext_gc.x,ext_gc.y);
        //let x = x as u64;
        // TEST END*/
        if gcd != 1 {
            return None;                //return Err("Error: e and phi(n) are not coprime (GCD != 1).");
        }
        //let d = x.rem_euclid(phi_n) as BigNum;  // Normalize `d` into the positive range [0, phi(n) - 1]
        //(e * d) % phi_n =  (E%phi_n * d%phi_n)%phi_n (maths)
        if (e.rem_euclid(phi_n)* d.rem_euclid(phi_n)).rem_euclid(phi_n) != 1 {
            println!("calculate_check_private_exposant KO : d {}, e {:?}, phi_n {:?}",d,e, phi_n);
            return None; //return Err("Validation failed: (e * d) mod phi(n) != 1.");
        }

        println!("calculate_check_private_exposant OK : e {:?}, phi_n {:?}",e, phi_n);
        // 5. Security validation: prevent Wiener's small private exponent attack
        if RsaCrypto::check_wiener_attack_protection(d, n) {
            return None; //return Err("Security error: private exponent d is too small (vulnerable to Wiener's attack).");
        }

        Some(d)
    }
    /// Checks if the private exponent `d` is vulnerable to Wiener's attack: d < (1/3) * n^(1/4).
    ///  norms as standard FIPS 186-4 / 186-5 du NIST
    /// Uses integer arithmetic to avoid floating-point precision issues:
    /// d < (1/3) * n^(1/4)  <=>  81 * d^4 < n  <=>  9 * d^2 <= isqrt(n)
    fn check_wiener_attack_protection(d: BigNum,n:BigNum) -> bool{
        // Use checked arithmetic to safely handle large values of `d` without overflowing.
        // If 9 * d^2 overflows i128, `d` is definitely large enough to be safe.
        let d_squared = match d.checked_mul(d) {
            Some(val) => val,
            None => return false,
        };
        let nine_d_squared = match d_squared.checked_mul(9) {
            Some(val) => val,
            None => return false,
        };
        nine_d_squared <= n.isqrt()
    }
}
trait RandomPrimeMR {
    fn generate_prime(size: PrimeSize) ->  Self;
    fn get_random(size: PrimeSize) -> Self;
    fn is_prime_check_small_primes(&mut self) -> bool ;
    fn is_prime_check_miller_rabin_iter(&mut self) -> bool;
    fn is_prime_check_miller_rabin(&mut self,a: PrimeNum ,d :PrimeNum,s :u32) -> bool ;
}
trait BigNumMaths{
    fn d_mod_pow(base: Self, exp: Self, modulus : Self) -> BigNum;
    fn d_extended_gcd(a: Self, b: Self) -> (BigNum, BigNum, BigNum);
    fn as_ext(&self) -> BigNumExtended;
}

impl BigNumMaths for BigNum {
    /// (base^exp) mod (modulus)
    fn d_mod_pow(base: BigNum, mut exp: BigNum, modulus : BigNum) -> BigNum {
        BigNumExtended::d_mod_pow(base as BigNumExtended, exp as BigNumExtended, modulus   as BigNumExtended)
    }
    /// Computes the GCD and Bézout coefficients (u, v) such that: a*u + b*v = = gcd(a, b) => Extended Euclidean Algorithm
    fn d_extended_gcd(a: BigNum, b: BigNum) -> (BigNum, BigNum, BigNum) {
        BigNumExtended::d_extended_gcd(a as BigNumExtended, b as BigNumExtended)
    }
    fn as_ext(&self) -> BigNumExtended {*self as i128}
}
impl BigNumMaths for BigNumExtended {
    /// (base^exp) mod (modulus)
    fn d_mod_pow(base: BigNumExtended, mut exp: BigNumExtended, modulus : BigNumExtended) -> BigNum {
        let mut result: u128 = 1;
        let mut b = base as u128 % modulus as u128;
        let m = modulus as u128;
        while exp > 0 {
            if exp & 1 == 1 {
                result = (result * b) % m;
            }
            b = (b * b) % m;
            exp >>= 1;
        }
        result as BigNum
    }
    /// Computes the GCD and Bézout coefficients (u, v) such that: a*u + b*v = = gcd(a, b) => Extended Euclidean Algorithm
    fn d_extended_gcd(a: BigNumExtended, b: BigNumExtended) -> (BigNum, BigNum, BigNum) {
        let (mut r, mut r_suiv) = (a, b);
        let (mut u, mut u_suiv) = (1, 0);
        let (mut v, mut v_suiv) = (0, 1);

        while r_suiv != 0 {
            let quotient = r / r_suiv;
            let temp_r = r - quotient * r_suiv;
            r = r_suiv;
            r_suiv = temp_r;
            let temp_u = u - quotient * u_suiv;
            u = u_suiv;
            u_suiv = temp_u;
            let temp_v = v - quotient * v_suiv;
            v = v_suiv;
            v_suiv = temp_v;
        }
        // here we don't provide x,y as extended_gcd, but a Normalized value at positive range
        (r as BigNum, u.rem_euclid(b) as BigNum, v.rem_euclid(a)  as BigNum)
    }
    fn as_ext(&self) -> BigNumExtended {*self}
}
impl RandomPrimeMR for PrimeNum{
    fn generate_prime(size: PrimeSize) -> PrimeNum {
        let mut prime = 0 as PrimeNum;
        while prime == 0 {
            prime = PrimeNum::get_random(size);
            if prime.is_prime_check_small_primes() {
                prime.is_prime_check_miller_rabin_iter();
            }
        };
        prime
    }
    fn get_random(size: PrimeSize) -> PrimeNum {
        //note (size: PrimeSize) must take care than th returned PrimeNum * any other returned PrimeNum < PrimeNum::MAX()
        if size <= 1 {
            return 0;
        }
        let mut r = getrandom::u64().unwrap_or(0);
        let min = (size as f64).sqrt().floor() as u64;
        let min_byte_num = 64 - min.leading_zeros();
        for i in 0 .. min.leading_zeros(){
            let rand_range =  (r % size as u64  ) as PrimeNum;
            //println!("from {:?} to {:?} - Get {:?}",min,size,rand_range);
            if rand_range > min {return rand_range;}
            r = r>>1;
        }
        0 as PrimeNum
    }
    fn is_prime_check_small_primes(&mut self) -> bool {
        if *self  <= 2 {
            *self = 0;
            return false;
        }
        // 1. Fast pre-check using small primes
        const SMALL_PRIMES: [u64; 12] =[2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]; // todo("WHEN BIG NUM WILL BE DIFFERENT, WE NEED TO ADAPT")
        for &p in &SMALL_PRIMES {
            if *self == p { return true; }
            if self.is_multiple_of(p) {  // todo("WHEN BIG NUM WILL BE DIFFERENT, WE NEED TO ADAPT : implementing is_multiple_of for BIGNUM")
                *self = 0;
                return false;
            }
        }
        true
    }
    fn is_prime_check_miller_rabin_iter(&mut self) -> bool {
        // 2. Write n - 1 as d * 2^s
        let mut d = *self - 1;
        let s = d.trailing_zeros();  // todo("WHEN BIG NUM WILL BE DIFFERENT, WE NEED TO ADAPT : implementing trailing_zeros for BIGNUM")
        d >>= s;

        // 3. Test only 7 deterministic bases
        // note for 2^32 use 2, 7, 61
        //      for 2^64 use 2, 325, 9375, 28178, 450775, 9780504, 1795265022
        const BASES: [u64; 7] = [2, 325, 9375, 28178, 450775, 9780504, 1795265022];  // todo("WHEN BIG NUM WILL BE DIFFERENT, WE NEED TO ADAPT")
        for &a in &BASES {
            // Skip if 'a' is a multiple of 'n' (handles edge cases when n < largest base)
            if a % *self == 0 {
                continue;
            }
            if !self.is_prime_check_miller_rabin(a, d, s) {
                return false;
            }
        }

        true
    }
    fn is_prime_check_miller_rabin(&mut self,a: BigNum ,d : BigNum,s :u32) -> bool {
        let mut x = BigNum::d_mod_pow(a, d, *self);
        if x == 1 || x == *self - 1 {
            return true;
        }
        for _ in 1..s {
            // Use u128 to prevent overflow when squaring large u64 numbers
            x = ((x as i128 * x as i128) % *self as i128) as BigNum;
            if x == *self - 1 {
                return true;
            }
        }
        *self=0;
        false
    }
}
#[derive(Debug, Clone, Copy)]
pub enum SignatureAlgo{
    None,
    Basic(HashAlgo),
    PPS(),
    PCKS(),
}
impl SignatureAlgo {
    pub fn calcul_signature(&self, message: &Message, own_k : &RsaPrivateKey) -> Signature {
        match self {
            SignatureAlgo::None => {0 as Message}
            SignatureAlgo::Basic(hash_halgo) => {SignatureAlgo::sign_basic(message,own_k,hash_halgo)}
            SignatureAlgo::PPS() => {SignatureAlgo::sign_PPS(message /* TODO("add usefully params")*/)}
            SignatureAlgo::PCKS() => {SignatureAlgo::sign_PCKS(message /* TODO("add usefully params")*/)}
        }
    }
    pub fn check_signature(&self, signature: Signature,encrypted :&Message, dist_k : &RsaPublicKey) -> bool {
        match self {
            SignatureAlgo::None => {true}
            SignatureAlgo::Basic(hash_halgo) => {SignatureAlgo::check_sign_basic(signature,encrypted,dist_k,hash_halgo)}
            SignatureAlgo::PPS() => {SignatureAlgo::check_sign_PPS(signature /* TODO("add usefully params")*/)}
            SignatureAlgo::PCKS() => {SignatureAlgo::check_sign_PCKS(signature /* TODO("add usefully params")*/)}
        }
    }
    fn sign_basic( message : &Message, own_k : &RsaPrivateKey, hash_algo : &HashAlgo) -> Signature {
        let digest = hash_algo.hash(message);
        PrimeNum::d_mod_pow(digest,own_k.d,own_k.n) as Signature
    }
    fn sign_PPS(message : &Message /* TODO("add usefully params")*/) -> Signature {
        todo!("PPS signature ");
    }
    fn sign_PCKS( message : &Message/* TODO("add usefully params")*/) -> Signature {
        todo!("PCKS signature,");
    }
    fn check_sign_basic(signature: Signature,encrypted :&Message, dist_k : &RsaPublicKey, hash_algo : &HashAlgo) -> bool {
        let digest = hash_algo.hash(encrypted);
        let unlocked_signature = PrimeNum::d_mod_pow(signature,dist_k.e as BigNum,dist_k.n) as Signature;
        digest == unlocked_signature
    }
    fn check_sign_PPS(message : Signature /* TODO("add usefully params")*/) -> bool {
        todo!("check PPS signature ");
    }
    fn check_sign_PCKS( message : Signature/* TODO("add usefully params")*/) -> bool {
        todo!("check PCKS signature,");
    }
}
#[derive(Debug, Clone, Copy)]
pub enum CryptoAlgo{
    None,ModularExponentiation,OAEP
}
impl CryptoAlgo{
    fn encrypt(&self, message: Message, dist_k : &RsaPublicKey) -> Message {
        match self{
            CryptoAlgo::None => message,
            CryptoAlgo::ModularExponentiation => {
                PrimeNum::d_mod_pow(message, dist_k.e as BigNum, dist_k.n)
            },
            CryptoAlgo::OAEP => {
                todo! ("OAEP encryption")
            }
        }
    }
    fn decrypt(&self, message: Message, own_k : &RsaPrivateKey) -> Message {
        match self{
            CryptoAlgo::None => message,
            CryptoAlgo::ModularExponentiation => {
                PrimeNum::d_mod_pow(message, own_k.d, own_k.n)
            },
            CryptoAlgo::OAEP => {
                CryptoAlgo::oaep_process(message /* TODO("add usefully params") */)
            }
        }
    }
    fn oaep_process (message : Message /* TODO("add usefully params") */) -> Message {
        todo! ("OAEP encryption / decryption")
    }
}
#[derive(Debug, Clone, Copy)]
pub enum HashAlgo{
    None,
    Sha256,
}
impl HashAlgo{
    pub fn hash(&self, message: &Message) -> Message {
        match self{
            HashAlgo::None => {0 as Message}
            HashAlgo::Sha256 => {
                todo!("HashAlgo::Sha256")
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use num_integer::Integer;
    use super::*;
    #[test]
    fn test_math_bignum_gcd(){
        let a =  BigNum::get_random(PrimeSize::MAX);
        let b = BigNum::get_random(PrimeSize::MAX);
        let (gcd,x,y) = BigNum::d_extended_gcd(a,b);
        let igcd = a.as_ext().extended_gcd(&b.as_ext());
        assert_eq!(gcd, igcd.gcd as BigNum);
        assert_eq!(x, igcd.x.rem_euclid(b as i128) as BigNum);
        assert_eq!(y, igcd.y.rem_euclid(a as i128) as BigNum);
    }

    #[test]
    fn test_prime_generation(){
        for i in 0 ..500 {
            let a = PrimeNum::generate_prime(PrimeSize::MAX);
            assert!(a <= PrimeSize::MAX as BigNum);
            println!("{:?}", a);
            assert_ne!(a%2 ,0)
        }
        for i in 0 ..500 {
            let a = PrimeNum::generate_prime(32);
            assert!(a >= 2);
            println!("{:?}", a);
            assert_ne!(a%2 ,0)
        }
    }

    #[test]
    fn test_calculate_check_private_exposant(){
        assert_eq!(RsaCrypto::calculate_check_private_exposant(7,65,40).unwrap(),23);
        assert_eq!(RsaCrypto::calculate_check_private_exposant(7,77,60).unwrap(),43);
        assert_eq!(RsaCrypto::calculate_check_private_exposant(7,221,192).unwrap(),55);
    }

    #[test]
    fn test_calculate_check_private_exposant_err_coprime(){
        assert_eq!(RsaCrypto::calculate_check_private_exposant(8,26,12),None)
    }
    #[test]
    fn test_calculate_check_private_exposant_err_too_low(){
        assert_eq!(RsaCrypto::calculate_check_private_exposant(1,26,12),None);
        assert_eq!(RsaCrypto::calculate_check_private_exposant(7,1,12),None);
        assert_eq!(RsaCrypto::calculate_check_private_exposant(7,26,27),None);
    }

    fn basic_crypto() {
        let algo_handler = RsaAlgoHandler{
            norm_number: 60,
            nb_iter_mr : 10,
            signature_algo: SignatureAlgo::None,
            crypto_algo: CryptoAlgo::ModularExponentiation,
        };
        let (alice_private_key,alice_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();
        let (bob_private_key,bob_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();

        println!("bob_public_key {:?}" ,bob_public_key);
        println!("bob_private_key {:?}" ,bob_private_key);

        let alice_server_rsa = RsaCrypto{
            distant_public_key: bob_public_key,
            local_private_key: alice_private_key,
            algo_handler,
        };
        let bob_server_rsa = RsaCrypto{
            distant_public_key: alice_public_key,
            local_private_key: bob_private_key,
            algo_handler,
        };
        let alice_message = algo_handler.norm_number as Message; // let's say that alice wants to send the biggest number possible
        if let Some((alice_signature,alice_encrypted)) = alice_server_rsa.encrypt_sign(alice_message){
            let bob_message_from_alice = bob_server_rsa.decrypt_when_sign_valid(alice_signature,alice_encrypted);

            println!("alice_encrypted {:?}" ,alice_encrypted);
            println!("alice_message: {:?}", alice_message);
            println!("bob_message_from_alice: {:?}", bob_message_from_alice);
            assert_eq!(alice_message, bob_message_from_alice);
        }else{
            // would happen when alice send a message > algo_handler.norm_number
            panic!();
        }
    }
    #[test]
    fn test_basic_crypto() {
        for i in 0 ..5 {basic_crypto()}
    }

}

