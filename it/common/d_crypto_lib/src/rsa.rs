
type PrimeNum = u64; // for Now : PrimeNum cannot be bigger than u64
type PrimeSize = u16;
type ExpoNUm = u64;
type MrIter = u32;
type Message = u64; // todo!("is not it a better type for message ? for example something capable to hols both message and signature separately? ")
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
    p_n : PrimeNum, // (p-1)(q-1) ; Euler’s totient : φ(n)
    d : ExpoNUm,    // e × d ≡ 1 (mod φ(n))
}
pub struct RsaPublicKey{
    n : PrimeNum,   // p*q
    e : ExpoNUm,    // exponent (chosen), should be high for example 65537
}
impl RsaCrypto {
    pub fn generate_keys(algo_handler : &RsaAlgoHandler) -> Option<(RsaPrivateKey,RsaPublicKey)> {
        if RsaCrypto::validate_rsa_norm(algo_handler.norm_number) {
            let prime_size = algo_handler.norm_number / 2; //todo check if that's exact
            let p = RsaCrypto::generate_prime(prime_size, algo_handler.nb_iter_mr);
            let q = RsaCrypto::generate_odd_random_only_for_test(prime_size, algo_handler.nb_iter_mr); // to replace by generate_prime
            let n = p * q;
            let p_n = (p - 1) * (q - 1);
            let e = RsaCrypto::choose_public_exposant();
            let d = RsaCrypto::calculate_private_exposant();
            let priv_k = RsaPrivateKey { p, q,n, p_n, d, };
            let pub_k = RsaPublicKey { n, e, };
            Some(( priv_k,pub_k ))
        } else { None }
    }
    pub fn encrypt_sign(&self, message: Message) -> (Signature,Message) {
        let encrypted =  self.algo_handler.crypto_algo.encrypt(message, &self.distant_public_key);
        let mut signature = self.algo_handler.signature_algo.calcul_signature(&encrypted,&self.local_private_key);
        (signature,encrypted)
    }
    pub fn decrypt_when_sign_valid(&self, signature : Signature, encrypted: Message) -> Message {
        if self.algo_handler.signature_algo.check_signature(signature,&encrypted, &self.distant_public_key) {
            self.algo_handler.crypto_algo.decrypt(encrypted,&self.local_private_key)
        }else{0 as Message}
    }
    fn validate_rsa_norm(rsa_norm: PrimeSize) -> bool {
        // rsa norm is even, and should be lower than X
        // for now X is 32 so the prime numbers (and their multiplications) fit into u64.
        // it will be later changed to 4096 and later even more... to respect the crypto recommendations
        rsa_norm <= 32 && rsa_norm % 2 == 0 // 4096
    }
    fn generate_prime(size: PrimeSize, nb_iter_mr: MrIter) -> PrimeNum {
        let prime = RsaCrypto::generate_odd_random(size);
        if RsaCrypto::check_small_prime(prime) {
            if RsaCrypto::check_miller_rabin_iter(prime, nb_iter_mr) {
                prime
            } else { 0 }
        } else { 0 }
    }

    fn generate_odd_random(size: PrimeSize) -> PrimeNum {
        //todo!()

        11
    }
    fn generate_odd_random_only_for_test(size: PrimeSize, nb_iter_mr: MrIter) -> PrimeNum {
        //todo!()
        13
    }
    fn check_small_prime(prime: PrimeNum) -> bool {
        //todo!()
        true
    }
    fn check_miller_rabin_iter(prime: PrimeNum, nb_iter_mr: MrIter) -> bool {
        let mut i = 0;
        let mut is_prime = true;
        while (i < nb_iter_mr && is_prime == true) {
            is_prime = RsaCrypto::check_miller_rabin(prime);
            i = i + 1;
        }
        is_prime
    }
    fn check_miller_rabin(prime: PrimeNum /* todo(add necessary params) */) -> bool {
        //todo!("miller_rabin algo")
        true
    }
    fn choose_public_exposant() -> ExpoNUm {
        //todo!()
        7
    }
    fn calculate_private_exposant() -> ExpoNUm {
        //todo!()
        103
    }
}
static mut GLOBAL_MUT_VAR: PrimeNum = 0;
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
        CryptoAlgo::modular_exponentiation(digest,own_k.d,own_k.n) as Signature
    }
    fn sign_PPS(message : &Message /* TODO("add usefully params")*/) -> Signature {
        todo!("PPS signature ");
    }
    fn sign_PCKS( message : &Message/* TODO("add usefully params")*/) -> Signature {
        todo!("PCKS signature,");
    }
    fn check_sign_basic(signature: Signature,encrypted :&Message, dist_k : &RsaPublicKey, hash_algo : &HashAlgo) -> bool {
        let digest = hash_algo.hash(encrypted);
        let unlocked_signature = CryptoAlgo::modular_exponentiation(signature,dist_k.e,dist_k.n);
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
                CryptoAlgo::modular_exponentiation(message, dist_k.e, dist_k.n)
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
                CryptoAlgo::modular_exponentiation(message, own_k.d, own_k.n)
            },
            CryptoAlgo::OAEP => {
                CryptoAlgo::oaep_process(message /* TODO("add usefully params") */)
            }
        }
    }
    fn modular_exponentiation(mut base: Message, mut exp: ExpoNUm, modulus : PrimeNum) -> Message {
        if modulus == 1 {
            return 0;
        }
        let mut result = 1;
        base = base % modulus;
        while exp > 0 {
            if exp % 2 == 1 {
                result = (result * base) % modulus;
            }
            exp = exp >> 1;
            base = (base * base) % modulus;
        }
        result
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
    fn basic_crypto() {
        let algo_handler = RsaAlgoHandler{
            norm_number: 8,
            nb_iter_mr : 10,
            signature_algo: SignatureAlgo::None,
            crypto_algo: CryptoAlgo::ModularExponentiation,
        };
        let (alice_private_key,alice_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();
        let (bob_private_key,bob_public_key) = RsaCrypto::generate_keys(&algo_handler).unwrap();
        let alice_serveur_rsa = RsaCrypto{
            distant_public_key: bob_public_key,
            local_private_key: alice_private_key,
            algo_handler,
        };
        let bob_serveur_rsa = RsaCrypto{
            distant_public_key: alice_public_key,
            local_private_key: bob_private_key,
            algo_handler,
        };
        let alice_message = 55 as Message;
        let (alice_signature,alice_encrypted) = alice_serveur_rsa.encrypt_sign(alice_message);
        let bob_message_from_alice = bob_serveur_rsa.decrypt_when_sign_valid(alice_signature,alice_encrypted);
        assert_eq!(alice_message, bob_message_from_alice);
    }
}

