//! Frozen code is protected once, then reused verbatim by every checkpoint.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use rusqlite::{Connection, TransactionBehavior, params};
use std::sync::{Arc, OnceLock};
use uuid::Uuid;
use zeroize::Zeroizing;

const FORMAT: &str = "provider-script-v1";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    format: String,
    id: Uuid,
    sealed: String,
}

fn check(script: &Script) -> Result<()> {
    script.validate()?;
    ensure!(
        script.language == Language::Lua
            && script.trigger == Trigger::Provider
            && script.revision > 0,
        "Invalid saved download provider"
    );
    Ok(())
}

/// Reading a download leaves its copy sealed. Only this account on this computer can unlock
/// one, so a copy from elsewhere stops its own download and not the whole list.
#[derive(Clone)]
pub struct FrozenScript {
    sealed: Sealed,
    script: Arc<OnceLock<Script>>,
}
impl FrozenScript {
    pub fn new(script: Script) -> Result<Self> {
        check(&script)?;
        let id = Uuid::parse_str(&script.id)?;
        let mut bytes = Zeroizing::new(serde_json::to_vec(&script)?);
        let sealed = crate::protected_data::seal(id, &mut bytes)
            .context("Cannot protect frozen provider source")?;
        Ok(Self {
            sealed: Sealed {
                format: FORMAT.into(),
                id,
                sealed: STANDARD.encode(&sealed),
            },
            script: Arc::new(script.into()),
        })
    }

    /// The script, unlocked and checked the first time it is needed.
    pub fn unlock(&self) -> Result<&Script> {
        if let Some(script) = self.script.get() {
            return Ok(script);
        }
        let ciphertext = STANDARD.decode(&self.sealed.sealed)?;
        let bytes = crate::protected_data::open(self.sealed.id, &ciphertext)
            .context("Cannot unlock provider source with this system account")?;
        let script: Script = serde_json::from_slice(&bytes)?;
        check(&script)?;
        ensure!(
            Uuid::parse_str(&script.id)? == self.sealed.id,
            "Invalid protected provider identity"
        );
        Ok(self.script.get_or_init(|| script))
    }
}
impl std::fmt::Debug for FrozenScript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrozenScript")
            .field("id", &self.sealed.id)
            .finish_non_exhaustive()
    }
}
impl Serialize for FrozenScript {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.sealed.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for FrozenScript {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Protected(Sealed),
            Legacy(Script),
        }
        let result = match Saved::deserialize(deserializer)? {
            Saved::Legacy(script) => Self::new(script),
            Saved::Protected(sealed) => (|| -> Result<Self> {
                // An extension's frozen copy holds all of its Lua, so this is the
                // base64 of the most that protected_data can seal.
                ensure!(
                    sealed.format == FORMAT && sealed.sealed.len() <= 720_000,
                    "Invalid protected provider source"
                );
                Ok(Self {
                    sealed,
                    script: Arc::default(),
                })
            })(),
        };
        result.map_err(serde::de::Error::custom)
    }
}

/// Upgrade active rows atomically. Historical backups/free pages cannot be erased here.
pub(crate) fn upgrade(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row(
        "SELECT data_version FROM profile_format WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    if version >= 3 {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let rows = tx
        .prepare("SELECT id,data FROM jobs WHERE json_type(data,'$.provider')='object'")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, data) in &rows {
        let job = crate::store::decode_job(id, data)?;
        tx.execute(
            "UPDATE jobs SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&job)?, id],
        )?;
    }
    let has_provider: bool = !rows.is_empty() || tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM automation_scripts WHERE json_extract(data,'$.trigger.kind')='provider')",
        [], |r| r.get(0))?;
    if has_provider {
        super::protect_profile(&tx)?;
    }
    tx.commit()?;
    Ok(())
}
