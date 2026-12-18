#![no_std]
//! ArisanChain — rotating savings (arisan) without a treasurer.
//!
//! Purpose: in a traditional arisan, one person (the bendahara) holds
//! everyone's money until payout day. If they disappear, the group loses.
//! ArisanChain removes that trust: every member deposits the same fixed
//! amount into the contract each round; the moment the last member pays,
//! the whole pot is released automatically to this round's recipient in
//! rotation order. If a round stalls past its deadline, anyone who paid
//! can reclaim their deposit — nobody's money is ever stuck with a person.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env, Vec,
};

#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    Token,
    Amount,
    Members,
    Round,
    RoundSecs,
    RoundStart,
    Paid(Address),
    PaidCount,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    NotMember = 3,
    AlreadyPaid = 4,
    RoundNotExpired = 5,
    NothingToRefund = 6,
    InvalidConfig = 7,
}

#[contract]
pub struct ArisanChain;

#[contractimpl]
impl ArisanChain {
    /// Create a circle: fixed `amount` (in token base units) per member
    /// per round, `members` in payout rotation order, each round lasts
    /// `round_secs` seconds before refunds unlock.
    pub fn initialize(
        env: Env,
        token: Address,
        amount: i128,
        members: Vec<Address>,
        round_secs: u64,
    ) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Token) {
            return Err(Error::AlreadyInitialized);
        }
        if amount <= 0 || members.len() < 2 || round_secs == 0 {
            return Err(Error::InvalidConfig);
        }
        let s = env.storage().instance();
        s.set(&DataKey::Token, &token);
        s.set(&DataKey::Amount, &amount);
        s.set(&DataKey::Members, &members);
        s.set(&DataKey::Round, &0u32);
        s.set(&DataKey::RoundSecs, &round_secs);
        s.set(&DataKey::RoundStart, &env.ledger().timestamp());
        s.set(&DataKey::PaidCount, &0u32);
        Ok(())
    }

    /// Deposit this round's fixed amount. When the last member pays, the
    /// full pot goes to the round's recipient automatically and the next
    /// round opens. Returns the recipient if the pot was released.
    pub fn deposit(env: Env, member: Address) -> Result<Option<Address>, Error> {
        member.require_auth();
        let s = env.storage().instance();
        let token: Address = s.get(&DataKey::Token).ok_or(Error::NotInitialized)?;
        let amount: i128 = s.get(&DataKey::Amount).unwrap();
        let members: Vec<Address> = s.get(&DataKey::Members).unwrap();
        if !members.contains(&member) {
            return Err(Error::NotMember);
        }
        let paid_key = DataKey::Paid(member.clone());
        if s.get::<_, bool>(&paid_key).unwrap_or(false) {
            return Err(Error::AlreadyPaid);
        }
        token::Client::new(&env, &token).transfer(
            &member,
            &env.current_contract_address(),
            &amount,
        );
        s.set(&paid_key, &true);
        let paid_count: u32 = s.get(&DataKey::PaidCount).unwrap_or(0) + 1;
        s.set(&DataKey::PaidCount, &paid_count);
        env.events()
            .publish((symbol_short!("deposit"), member.clone()), amount);

        if paid_count == members.len() {
            let round: u32 = s.get(&DataKey::Round).unwrap_or(0);
            let recipient = members.get(round % members.len()).unwrap();
            let pot = amount * members.len() as i128;
            token::Client::new(&env, &token).transfer(
                &env.current_contract_address(),
                &recipient,
                &pot,
            );
            // open next round
            for m in members.iter() {
                s.remove(&DataKey::Paid(m));
            }
            s.set(&DataKey::PaidCount, &0u32);
            s.set(&DataKey::Round, &(round + 1));
            s.set(&DataKey::RoundStart, &env.ledger().timestamp());
            env.events()
                .publish((symbol_short!("payout"), recipient.clone()), pot);
            return Ok(Some(recipient));
        }
        Ok(None)
    }

    /// If a round stalls past its deadline, a member who already paid can
    /// take their deposit back. The round restarts once everyone who paid
    /// has reclaimed (paid_count returns to zero).
    pub fn claim_refund(env: Env, member: Address) -> Result<i128, Error> {
        member.require_auth();
        let s = env.storage().instance();
        let token: Address = s.get(&DataKey::Token).ok_or(Error::NotInitialized)?;
        let amount: i128 = s.get(&DataKey::Amount).unwrap();
        let round_secs: u64 = s.get(&DataKey::RoundSecs).unwrap();
        let round_start: u64 = s.get(&DataKey::RoundStart).unwrap();
        if env.ledger().timestamp() < round_start + round_secs {
            return Err(Error::RoundNotExpired);
        }
        let paid_key = DataKey::Paid(member.clone());
        if !s.get::<_, bool>(&paid_key).unwrap_or(false) {
            return Err(Error::NothingToRefund);
        }
        s.remove(&paid_key);
        let paid_count: u32 = s.get(&DataKey::PaidCount).unwrap_or(0);
        s.set(&DataKey::PaidCount, &paid_count.saturating_sub(1));
        if paid_count <= 1 {
            s.set(&DataKey::RoundStart, &env.ledger().timestamp());
        }
        token::Client::new(&env, &token).transfer(
            &env.current_contract_address(),
            &member,
            &amount,
        );
        env.events()
            .publish((symbol_short!("refund"), member), amount);
        Ok(amount)
    }

    /// Read-only circle state for the app UI.
    pub fn state(env: Env) -> (u32, u32, u32, i128, Option<Address>) {
        let s = env.storage().instance();
        let members: Vec<Address> = s.get(&DataKey::Members).unwrap_or(Vec::new(&env));
        let round: u32 = s.get(&DataKey::Round).unwrap_or(0);
        let paid: u32 = s.get(&DataKey::PaidCount).unwrap_or(0);
        let amount: i128 = s.get(&DataKey::Amount).unwrap_or(0);
        let next = if members.is_empty() {
            None
        } else {
            members.get(round % members.len())
        };
        (round, paid, members.len(), amount, next)
    }

    pub fn has_paid(env: Env, member: Address) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Paid(member))
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token::StellarAssetClient, Env};

    #[test]
    fn full_rotation_and_refund() {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin.clone());
        let token = token_id.address();
        let sac = StellarAssetClient::new(&env, &token);
        let a = Address::generate(&env);
        let b = Address::generate(&env);
        let c = Address::generate(&env);
        for m in [&a, &b, &c] {
            sac.mint(m, &1_000);
        }
        let cid = env.register_contract(None, ArisanChain);
        let client = ArisanChainClient::new(&env, &cid);
        client.initialize(
            &token,
            &100,
            &Vec::from_array(&env, [a.clone(), b.clone(), c.clone()]),
            &3600,
        );
        // round 0: everyone pays, pot 300 goes to a
        assert_eq!(client.deposit(&a), None);
        assert_eq!(client.deposit(&b), None);
        assert_eq!(client.deposit(&c), Some(a.clone()));
        let tok = token::Client::new(&env, &token);
        assert_eq!(tok.balance(&a), 1_000 - 100 + 300);
        // round 1 stalls: only b pays, deadline passes, b refunds
        assert_eq!(client.deposit(&b), None);
        env.ledger().set_timestamp(env.ledger().timestamp() + 3601);
        assert_eq!(client.claim_refund(&b), 100);
        assert_eq!(tok.balance(&b), 1_000 - 100);
        let (round, paid, n, amount, next) = client.state();
        assert_eq!((round, paid, n, amount), (1, 0, 3, 100));
        assert_eq!(next, Some(b));
    }

    #[test]
    fn double_deposit_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract_v2(admin).address();
        let sac = StellarAssetClient::new(&env, &token);
        let a = Address::generate(&env);
        let b = Address::generate(&env);
        sac.mint(&a, &1_000);
        sac.mint(&b, &1_000);
        let cid = env.register_contract(None, ArisanChain);
        let client = ArisanChainClient::new(&env, &cid);
        client.initialize(&token, &100, &Vec::from_array(&env, [a.clone(), b]), &3600);
        assert_eq!(client.deposit(&a), None);
        assert_eq!(client.try_deposit(&a), Err(Ok(Error::AlreadyPaid)));
    }

    #[test]
    fn non_member_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        let admin = Address::generate(&env);
        let token = env.register_stellar_asset_contract_v2(admin).address();
        let sac = StellarAssetClient::new(&env, &token);
        let a = Address::generate(&env);
        let b = Address::generate(&env);
        let outsider = Address::generate(&env);
        sac.mint(&outsider, &1_000);
        let cid = env.register_contract(None, ArisanChain);
        let client = ArisanChainClient::new(&env, &cid);
        client.initialize(&token, &100, &Vec::from_array(&env, [a, b]), &3600);
        assert_eq!(
            client.try_deposit(&outsider),
            Err(Ok(Error::NotMember))
        );
    }
}
