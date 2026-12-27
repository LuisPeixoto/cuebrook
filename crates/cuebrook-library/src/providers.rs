use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cuebrook_core::Moment;
use cuebrook_network::{Connection, Network};
use cuebrook_providers::{Key, KeyError, Provider, Service, Vault};
use serde::{Deserialize, Serialize};

use cuebrook_language::Translator;

use crate::plugins::plugin_of;
use crate::recordings::{LiveChoice, LiveEar};
use crate::speakers::Ears;
use crate::{Amount, Chosen, Engines, Library, Local, Options, Problem, Result, Translation, lock, now};

/// What the user decided about a service. The key is not here: only that there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Config {
    has_key: bool,
    model: String,
    address: String,
    /// The model for translating and for what understands a text.
    text_model: String,
    /// For each month, in millionths of a dollar. Zero sends nothing.
    limit: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            has_key: false,
            model: String::new(),
            address: String::new(),
            text_model: String::new(),
            limit: 10_000_000,
        }
    }
}

/// The outside services: which ones have a key, which model each one uses, and how much each one can cost.
pub struct Providers {
    path: PathBuf,
    vault: Vault,
    network: Arc<Network>,
    configs: Mutex<BTreeMap<String, Config>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: &'static str,
    pub name: &'static str,
    pub has_key: bool,
    pub model: String,
    pub text_model: String,
    pub transcribes: bool,
    pub translates: bool,
    /// It answers about a text, and does not only translate.
    pub writes: bool,
    pub address: String,
    pub limit: u64,
    /// Millionths of a dollar for a minute, when the service publishes it.
    pub price: Option<u64>,
    /// The same for a million letters to translate.
    pub text_price: Option<u64>,
    /// Since the first day of the month, by the published price.
    pub spent: u64,
    pub word_times: bool,
    pub finds_language: bool,
}

/// What each one published on 2026-12-25 for its first model, without discounts nor free minutes, in millionths of a dollar for
/// a minute. An estimate has to err on the expensive side.
fn price(service: Service) -> Option<u64> {
    match service {
        Service::OpenAi => Some(4_500),
        Service::Deepgram => Some(5_200),
        Service::AssemblyAi => Some(3_500),
        Service::Google => Some(24_000),
        Service::DeepL | Service::Compatible => None,
    }
}

/// The same for text, in millionths of a dollar for a million letters. OpenAI charges for tokens, of about four letters, going and
/// coming, and each request takes the instructions and the lines around: twice the text is what the measures gave.
fn text_price(service: Service) -> Option<u64> {
    match service {
        Service::OpenAi => Some(3_000_000),
        Service::Google => Some(20_000_000),
        Service::DeepL => Some(25_000_000),
        Service::Deepgram | Service::AssemblyAi | Service::Compatible => None,
    }
}

/// What some letters cost, rounded up.
fn text_cost(service: Service, letters: u64) -> u64 {
    text_price(service).map_or(0, |price| (letters * price).div_ceil(1_000_000))
}

/// What some milliseconds cost, rounded up.
fn cost(service: Service, milliseconds: u64) -> u64 {
    price(service).map_or(0, |price| (milliseconds * price).div_ceil(60_000))
}

/// The first moment of the month, UTC. The days are counted as in the calendar, without a library for it.
fn month_start(at: Moment) -> Moment {
    const DAY: i64 = 86_400_000;
    let days = at.0.div_euclid(DAY);
    // Howard Hinnant's algorithm: the day of the month from the days since 1970.
    let shifted = days + 719_468;
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5;
    Moment((days - day) * DAY)
}

fn service(id: &str) -> Result<Service> {
    Service::ALL.into_iter().find(|service| service.id() == id).ok_or(Problem::NotFound)
}

impl Providers {
    pub fn new(dir: &Path, network: Arc<Network>, vault: Vault) -> Self {
        let path = dir.join("providers.json");
        // A file that cannot be read is as if nothing was chosen: no service is used by mistake.
        let configs =
            fs::read_to_string(&path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Self { path, vault, network, configs: Mutex::new(configs) }
    }

    fn config(&self, service: Service) -> Config {
        lock(&self.configs).get(service.id()).cloned().unwrap_or_default()
    }

    fn change(&self, service: Service, work: impl FnOnce(&mut Config)) -> Result<()> {
        let mut configs = lock(&self.configs);
        let mut next = configs.clone();
        work(next.entry(service.id().to_owned()).or_default());
        let text =
            serde_json::to_string_pretty(&next).map_err(|_| Problem::Unexpected("providers: not written".into()))?;
        let fresh = self.path.with_extension("new");
        let mut file = fs::File::create(&fresh)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(fresh, &self.path)?;
        *configs = next;
        Ok(())
    }

    pub fn save_key(&self, id: &str, key: &str) -> Result<()> {
        let service = service(id)?;
        self.vault.set(service, &Key::new(key).ok_or(Problem::KeyRefused)?)?;
        self.change(service, |config| config.has_key = true)
    }

    pub fn remove_key(&self, id: &str) -> Result<()> {
        let service = service(id)?;
        self.vault.remove(service)?;
        self.change(service, |config| config.has_key = false)
    }

    pub fn set(&self, id: &str, model: &str, text_model: &str, address: &str, limit: u64) -> Result<()> {
        let [model, text_model, address] = [model, text_model, address].map(|text| text.trim().to_owned());
        if model.len() > 200 || text_model.len() > 200 || address.len() > 500 {
            return Err(Problem::ServiceRefused);
        }
        self.change(service(id)?, |config| {
            *config = Config { has_key: config.has_key, model, text_model, address, limit }
        })
    }

    fn provider(&self, service: Service) -> Result<Provider> {
        let config = self.config(service);
        let key = if config.has_key { self.vault.get(service)? } else { None };
        // A program of this same computer often asks for no key, and the form needs something in its place.
        let key = key.or_else(|| (service == Service::Compatible).then(|| Key::new("none")).flatten());
        Ok(Provider {
            service,
            key: key.ok_or(Problem::KeyMissing)?,
            model: if config.model.is_empty() { service.model().to_owned() } else { config.model },
            address: (service == Service::Compatible).then_some(config.address),
            network: Arc::clone(&self.network),
            patience: Duration::from_secs(1),
        })
    }

    /// The same service, to translate and to write.
    fn writer(&self, service: Service) -> Result<Provider> {
        let mut provider = self.provider(service)?;
        let chosen = self.config(service).text_model;
        provider.model = if chosen.is_empty() { service.text_model().to_owned() } else { chosen };
        Ok(provider)
    }

    /// Asks the service whether it knows the key, and says how long it took. No sound is sent.
    pub fn test(&self, id: &str) -> Result<u64> {
        let provider = self.provider(service(id)?)?;
        let start = Instant::now();
        provider.test()?;
        Ok(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
    }

    /// The connections of this session: who, why and how much was sent.
    pub fn connections(&self) -> Vec<Connection> {
        self.network.connections()
    }
}

impl Library {
    pub fn provider_views(&self, providers: &Providers) -> Result<Vec<ProviderView>> {
        let since = month_start(now());
        Service::ALL
            .into_iter()
            .map(|service| {
                let config = providers.config(service);
                Ok(ProviderView {
                    id: service.id(),
                    name: service.name(),
                    has_key: config.has_key,
                    text_model: if config.text_model.is_empty() {
                        service.text_model().to_owned()
                    } else {
                        config.text_model
                    },
                    transcribes: service.transcribes(),
                    translates: service.translates(),
                    writes: service.writes(),
                    model: if config.model.is_empty() { service.model().to_owned() } else { config.model },
                    address: config.address,
                    limit: config.limit,
                    price: price(service),
                    text_price: text_price(service),
                    spent: self.store().spent(service.id(), since)?,
                    word_times: service.abilities().word_times,
                    finds_language: service.abilities().finds_language,
                })
            })
            .collect()
    }
}

impl From<KeyError> for Problem {
    fn from(error: KeyError) -> Self {
        match error {
            KeyError::NoVault => Self::NoVault,
            KeyError::Denied => Self::VaultDenied,
        }
    }
}

/// Every engine of the app: the models of this computer, and the services the user turned on.
pub struct Motors {
    pub local: Arc<Local>,
    pub providers: Arc<Providers>,
    pub extensions: Arc<crate::Extensions>,
}

impl Engines for Motors {
    fn choose(&self, options: &Options) -> Result<Chosen> {
        if let Some(plugin) = plugin_of(&options.model) {
            return Ok(Chosen { engine: self.extensions.engine(plugin)?, model: PathBuf::new(), voice: None });
        }
        match &options.service {
            None => self.local.choose(options),
            Some(id) => {
                let provider = self.providers.provider(service(id)?)?;
                Ok(Chosen { engine: Box::new(provider), model: PathBuf::new(), voice: None })
            }
        }
    }

    fn live_ear(&self, live: &LiveChoice, threads: usize, cancel: &AtomicBool) -> Result<Box<dyn LiveEar>> {
        self.local.live_ear(live, threads, cancel)
    }

    fn live_translator(&self, model: &str, threads: usize) -> Result<cuebrook_language::LiveTranslator> {
        self.local.live_translator(model, threads)
    }

    fn voices(&self) -> Result<cuebrook_voice::Voices> {
        self.local.voices()
    }

    fn stems(&self) -> Result<Vec<PathBuf>> {
        self.local.stems()
    }

    fn thinker(&self, mind: &crate::Mind, threads: usize) -> Result<Box<dyn cuebrook_language::Thinker>> {
        if let Some(plugin) = plugin_of(&mind.model) {
            return self.extensions.thinker(plugin);
        }
        match &mind.service {
            None => self.local.thinker(mind, threads),
            Some(id) => {
                let service = service(id)?;
                if service.writes() {
                    Ok(Box::new(self.providers.writer(service)?))
                } else {
                    Err(Problem::ServiceRefused)
                }
            }
        }
    }

    fn sense(&self, threads: usize) -> Result<crate::Sense> {
        self.local.sense(threads)
    }

    fn speaking(&self) -> Result<Vec<PathBuf>> {
        self.local.speaking()
    }

    fn ears(&self) -> Result<Ears> {
        self.local.ears()
    }

    fn extensions(&self) -> Result<Arc<crate::Extensions>> {
        Ok(Arc::clone(&self.extensions))
    }

    fn translator(&self, options: &Translation, threads: usize) -> Result<Box<dyn Translator>> {
        if let Some(plugin) = plugin_of(&options.model) {
            return self.extensions.translator(plugin);
        }
        match &options.service {
            None => self.local.translator(&options.model, threads),
            Some(id) => Ok(Box::new(self.providers.writer(service(id)?)?)),
        }
    }

    fn cost(&self, id: &str, what: Amount) -> u64 {
        let Ok(service) = service(id) else { return 0 };
        match what {
            Amount::Sound(milliseconds) => cost(service, milliseconds),
            Amount::Letters(letters) => text_cost(service, letters),
        }
    }

    fn allow(&self, id: &str, spent: u64, more: u64) -> Result<()> {
        // Without a published price there is nothing to count, and the account is of who gave the address.
        if spent + more > self.providers.config(service(id)?).limit { Err(Problem::LimitReached) } else { Ok(()) }
    }

    fn tasks(&self, most: usize) -> usize {
        self.local.acceleration.tasks().min(most)
    }

    fn threads(&self, automatic: usize) -> usize {
        self.local.acceleration.threads(automatic)
    }

    fn month_start(&self) -> Moment {
        month_start(now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_month_starts_on_its_first_day() {
        // 2026-12-25 15:30, 2028-02-29, 2027-01-01 and 1970-01-15, all UTC.
        for (at, start) in [
            (1_798_212_600_000, 1_796_083_200_000),
            (1_835_395_200_000, 1_832_976_000_000),
            (1_798_761_600_000, 1_798_761_600_000),
            (1_209_600_000, 0),
        ] {
            assert_eq!(month_start(Moment(at)), Moment(start), "{at}");
        }
    }

    #[test]
    fn the_cost_is_rounded_up() {
        assert_eq!(cost(Service::OpenAi, 60 * 60_000), 270_000, "an hour is 27 cents");
        assert_eq!((cost(Service::OpenAi, 1), cost(Service::OpenAi, 0), cost(Service::Compatible, 60_000)), (1, 0, 0));
    }

    #[test]
    fn what_was_chosen_is_kept_and_a_key_never_is() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Providers::new(dir.path(), Arc::default(), Vault::named("Cuebrook test, never written"));
        let providers = open();
        assert_eq!(providers.provider(Service::Deepgram).err(), Some(Problem::KeyMissing));
        assert_eq!(providers.save_key("openai", "two words").err(), Some(Problem::KeyRefused));
        providers.set("deepgram", " nova-3 ", "", "", 5_000_000).unwrap();
        assert_eq!(providers.set("nobody", "", "", "", 0), Err(Problem::NotFound));
        assert_eq!(
            open().config(Service::Deepgram),
            Config { model: "nova-3".into(), limit: 5_000_000, ..Config::default() }
        );
        fs::write(dir.path().join("providers.json"), "{broken").unwrap();
        assert!(!open().config(Service::Deepgram).has_key);
    }
}
