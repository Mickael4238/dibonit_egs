use getrandom;
type BigNum = u64; // for Now : BigNum cannot be bigger than u64
type PrimeNum = BigNum; //num-bigint lib to use? or maybe make a custom?
type PrimeSize = u16;
type ExpoNUm = u32;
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
pub struct RsaPrivateKey{
    p : PrimeNum,   // random ;  (max size)² = size_of<PrimeNum>()
    q : PrimeNum,   // random ;  (max size)² = size_of<PrimeNum>()
    n : PrimeNum,   // p*q
    d : BigNum,    // e × d ≡ 1 (mod φ(n))
}
pub struct RsaPublicKey{
    n : PrimeNum,   // p*q
    e : ExpoNUm,    // exponent (chosen), should be high for example 65537
}
impl RsaCrypto {
    pub fn generate_keys(algo_handler : &RsaAlgoHandler) -> Option<(RsaPrivateKey,RsaPublicKey)> {
        if RsaCrypto::validate_rsa_norm(algo_handler.norm_number) {
            let prime_size = algo_handler.norm_number / 2; //todo check if that's exact
            let p = PrimeNum::get_random(prime_size) as PrimeNum;
            let q = PrimeNum::get_random(prime_size) as PrimeNum;
            let n = p * q;
            let phi_n = RsaCrypto::euler_phi_n(p,q);
            let e = RsaCrypto::choose_public_exposant();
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
        *message <= self.algo_handler.norm_number as u64
    }
    fn euler_phi_n(p : PrimeNum,q:PrimeNum) -> BigNum {
        (p - 1) * (q - 1) as BigNum
    }
    fn validate_rsa_norm(rsa_norm: PrimeSize) -> bool {
        // rsa norm is even, and should be lower than X
        // for now X is 32 so the prime numbers (and their multiplications) fit into u64.
        // it will be later changed to 4096 and later even more... to respect the crypto recommendations
        rsa_norm <= 32 && rsa_norm % 2 == 0 // 4096
    }

    fn choose_public_exposant() -> ExpoNUm {
        //todo!()
        7
    }


    fn calculate_check_private_exposant(e : ExpoNUm,n: BigNum, phi_n : BigNum) -> Option<PrimeNum> {
        Some(103 as PrimeNum)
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
    fn mod_pow(base: Self, exp: Self, modulus : Self) -> Self;

}
impl BigNumMaths for BigNum {
    fn mod_pow(base: BigNum, mut exp: BigNum, modulus : BigNum) -> BigNum {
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
        let r = getrandom::u64().unwrap_or(0);
        (r % size as PrimeNum ) as PrimeNum
    }
    fn is_prime_check_small_primes(&mut self) -> bool {
        if *self  < 2 {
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
        let mut x = BigNum::mod_pow(a, d, *self);
        if x == 1 || x == *self - 1 {
            return true;
        }
        for _ in 1..s {
            // Use u128 to prevent overflow when squaring large u64 numbers
            x = ((x as u128 * x as u128) % *self as u128) as u64;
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
        PrimeNum::mod_pow(digest,own_k.d,own_k.n) as Signature
    }
    fn sign_PPS(message : &Message /* TODO("add usefully params")*/) -> Signature {
        todo!("PPS signature ");
    }
    fn sign_PCKS( message : &Message/* TODO("add usefully params")*/) -> Signature {
        todo!("PCKS signature,");
    }
    fn check_sign_basic(signature: Signature,encrypted :&Message, dist_k : &RsaPublicKey, hash_algo : &HashAlgo) -> bool {
        let digest = hash_algo.hash(encrypted);
        let unlocked_signature = PrimeNum::mod_pow(signature,dist_k.e as BigNum,dist_k.n) as Signature;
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
                PrimeNum::mod_pow(message, dist_k.e as BigNum, dist_k.n)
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
                PrimeNum::mod_pow(message, own_k.d, own_k.n)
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
    use super::*;
    #[test]
    fn test_prime_generation(){
        for i in 0 ..500 {
            let a = PrimeNum::generate_prime(PrimeSize::MAX);
            assert!(a <= PrimeSize::MAX as BigNum);
        }
        for i in 0 ..500 {
            let a = PrimeNum::generate_prime(5);
            assert!(a >= 2);
        }
    }
    #[test]
    fn basic_crypto() {
        let algo_handler = RsaAlgoHandler{
            norm_number: 32,
            nb_iter_mr : 10,
            signature_algo: SignatureAlgo::None,
            crypto_algo: CryptoAlgo::ModularExponentiation,
        };
        let (alice_private_key,alice_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();
        let (bob_private_key,bob_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();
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
            assert_eq!(alice_message, bob_message_from_alice);
        }else{
            // would happen when alice send a message > algo_handler.norm_number
            panic!();
        }
    }
}

