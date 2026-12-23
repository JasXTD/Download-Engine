//! Offline IP rules shared by the desktop and torrent helper.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha1w::{ISha256, Sha256};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{BufRead, BufReader, Read},
    net::IpAddr,
    path::{Path, PathBuf},
};

const MAX_ROWS: usize = 2_000_000;
const MAX_CSV: u64 = 128 * 1024 * 1024;
pub const MAX_ADDRESS_TEXT: usize = 8192;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilterSettings {
    pub addresses: String,
    #[serde(default)]
    pub ip_csv: Option<PathBuf>,
    pub countries: String,
    pub country_csv: Option<PathBuf>,
}

fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
}

impl FilterSettings {
    pub fn active(&self) -> bool {
        self.ip_csv.is_some()
            || tokens(&self.addresses).next().is_some()
            || tokens(&self.countries).next().is_some()
    }

    pub fn compile(&self) -> Result<Blocklist> {
        ensure!(
            self.addresses.len() <= MAX_ADDRESS_TEXT && self.countries.len() <= 1024,
            "Too many torrent peer rules"
        );
        let mut list = Blocklist::default();
        for token in tokens(&self.addresses) {
            list.add_rule(token)
                .with_context(|| format!("Invalid IP address or network: {token}"))?;
        }
        if let Some(path) = &self.ip_csv {
            list.add_ip_csv(path)?;
        }
        let mut wanted = BTreeSet::new();
        for code in tokens(&self.countries) {
            wanted.insert(country_code(code)?);
        }
        if !wanted.is_empty() {
            let path = self
                .country_csv
                .as_deref()
                .context("Choose an extracted IP-to-country CSV for the selected countries")?;
            list.add_countries(path, &wanted)?;
        }
        list.normalize();
        Ok(list)
    }
}

fn country_code(code: &str) -> Result<[u8; 2]> {
    let bytes = code.as_bytes();
    ensure!(
        bytes.len() == 2 && bytes.iter().all(u8::is_ascii_alphabetic),
        "Use two-letter country codes, for example MY or US"
    );
    Ok([bytes[0].to_ascii_uppercase(), bytes[1].to_ascii_uppercase()])
}

fn column(field: &str) -> &str {
    let field = field.trim();
    field
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(field)
}

fn open_rule_file(path: &Path, max_size: u64) -> Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, libc::O_NONBLOCK);
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= max_size,
        "Expected a regular file no larger than {max_size} bytes"
    );
    Ok(file)
}

fn read_csv(path: &Path, mut visit: impl FnMut(bool, &str) -> Result<()>) -> Result<()> {
    let file = open_rule_file(path, MAX_CSV)
        .context("Choose a readable, extracted CSV file up to 128 MiB")?;
    let mut input = BufReader::new(file.take(MAX_CSV + 1));
    let mut line = String::new();
    let mut total = 0;
    let mut first = true;
    for number in 1.. {
        line.clear();
        let len = (&mut input).take(513).read_line(&mut line)?;
        if len == 0 {
            break;
        }
        total += len as u64;
        ensure!(
            len <= 512 && total <= MAX_CSV && number <= MAX_ROWS + 1,
            "CSV exceeds the import limits at line {number}"
        );
        let row = line.trim_start_matches('\u{feff}').trim();
        if !row.is_empty() {
            visit(first, row).with_context(|| format!("Invalid CSV line {number}"))?;
            first = false;
        }
    }
    Ok(())
}

type Interval = (u128, u128);

#[derive(Debug, Default)]
pub struct Blocklist {
    v4: Vec<Interval>,
    v6: Vec<Interval>,
}

fn bits(ip: IpAddr) -> u128 {
    match ip {
        IpAddr::V4(ip) => u128::from(ip.to_bits()),
        IpAddr::V6(ip) => ip.to_bits(),
    }
}

impl Blocklist {
    pub fn blocks(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        let ranges = if ip.is_ipv4() { &self.v4 } else { &self.v6 };
        let key = bits(ip);
        let index = ranges.partition_point(|&(start, _)| start <= key);
        index > 0 && key <= ranges[index - 1].1
    }

    fn intervals(&mut self, ip: IpAddr) -> &mut Vec<Interval> {
        if ip.is_ipv4() {
            &mut self.v4
        } else {
            &mut self.v6
        }
    }

    fn add_rule(&mut self, text: &str) -> Result<()> {
        if let Some((first, last)) = text.split_once('-') {
            return self.add_range(first.parse()?, last.parse()?);
        }
        let (ip, prefix) = text
            .split_once('/')
            .map_or((text, None), |(ip, n)| (ip, Some(n)));
        let original: IpAddr = ip.parse()?;
        let ip = original.to_canonical();
        let width = if original.is_ipv4() { 32 } else { 128 };
        let prefix = prefix.map(str::parse::<u32>).transpose()?.unwrap_or(width);
        ensure!(prefix <= width, "Invalid IP prefix length");
        let host_bits = width - prefix;
        ensure!(
            ip.is_ipv6() || host_bits <= 32,
            "Use an IPv4 prefix or a mapped IPv6 prefix of at least 96"
        );
        let mask = u128::MAX.checked_shr(128 - host_bits).unwrap_or(0);
        self.intervals(ip).push((bits(ip) & !mask, bits(ip) | mask));
        Ok(())
    }

    fn add_ip_csv(&mut self, path: &Path) -> Result<()> {
        let original_count = self.v4.len() + self.v6.len();
        read_csv(path, |first_row, row| {
            let mut fields = row.split(',').map(column);
            match (fields.next(), fields.next(), fields.next()) {
                (Some("ip" | "address" | "cidr" | "network"), None, None)
                | (Some("ip_start"), Some("ip_end"), None)
                | (Some("start_ip"), Some("end_ip"), None)
                    if first_row => {}
                (Some(address), None, None) => self.add_rule(address)?,
                (Some(start), Some(end), None) => self.add_range(start.parse()?, end.parse()?)?,
                _ => anyhow::bail!("Expected an IP address, CIDR network, or start IP and end IP"),
            }
            ensure!(
                self.v4.len() + self.v6.len() <= MAX_ROWS,
                "Combined blocklist exceeds two million ranges"
            );
            Ok(())
        })?;
        ensure!(
            self.v4.len() + self.v6.len() > original_count,
            "The IP blocklist CSV has no rules"
        );
        Ok(())
    }

    fn add_range(&mut self, first: IpAddr, last: IpAddr) -> Result<()> {
        let (first, last) = if first.to_canonical().is_ipv4() && last.to_canonical().is_ipv4() {
            (first.to_canonical(), last.to_canonical())
        } else {
            (first, last)
        };
        ensure!(
            first.is_ipv4() == last.is_ipv4() && first <= last,
            "Use an ordered range of the same IP version"
        );
        self.intervals(first).push((bits(first), bits(last)));
        Ok(())
    }

    fn add_countries(&mut self, path: &Path, wanted: &BTreeSet<[u8; 2]>) -> Result<()> {
        let mut found = BTreeSet::new();
        read_csv(path, |header, row| {
            let mut fields = row.split(',').map(column);
            let (Some(first), Some(last), Some(code), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                anyhow::bail!("Expected start IP, end IP and country code");
            };
            if header && (first, last, code) == ("ip_start", "ip_end", "country") {
                return Ok(());
            }
            let code = country_code(code)?;
            let (first, last) = (first.parse::<IpAddr>()?, last.parse::<IpAddr>()?);
            ensure!(
                first.is_ipv4() == last.is_ipv4() && first <= last,
                "Invalid IP range"
            );
            if wanted.contains(&code) {
                ensure!(
                    self.v4.len() + self.v6.len() < MAX_ROWS,
                    "Combined blocklist exceeds two million ranges"
                );
                self.add_range(first, last)?;
                found.insert(code);
            }
            Ok(())
        })?;
        if let Some(code) = wanted.difference(&found).next() {
            anyhow::bail!(
                "The selected CSV contains no IP ranges for {}",
                std::str::from_utf8(code)?
            );
        }
        Ok(())
    }

    fn normalize(&mut self) {
        for ranges in [&mut self.v4, &mut self.v6] {
            ranges.sort_unstable();
            let mut count = 0;
            for index in 0..ranges.len() {
                let (start, end) = ranges[index];
                if count != 0 && start <= ranges[count - 1].1.saturating_add(1) {
                    ranges[count - 1].1 = end.max(ranges[count - 1].1);
                } else {
                    ranges[count] = (start, end);
                    count += 1;
                }
            }
            ranges.truncate(count);
        }
    }

    /// Only the effective ranges go to the helper. Neither a peer nor a changed
    /// CSV can alter an already-saved rule. IPv4 entries use eight bytes.
    pub fn snapshot(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(9 + self.v4.len() * 8 + self.v6.len() * 32);
        bytes.extend_from_slice(b"DEPB1");
        bytes.extend_from_slice(&(self.v4.len() as u32).to_be_bytes());
        for &(first, last) in &self.v4 {
            bytes.extend_from_slice(&(first as u32).to_be_bytes());
            bytes.extend_from_slice(&(last as u32).to_be_bytes());
        }
        for &(first, last) in &self.v6 {
            bytes.extend_from_slice(&first.to_be_bytes());
            bytes.extend_from_slice(&last.to_be_bytes());
        }
        bytes
    }

    pub fn load(folder: &Path, id: &str) -> Result<Self> {
        let path = snapshot_path(folder, id)?;
        const MAX: u64 = 9 + MAX_ROWS as u64 * 32;
        let file = open_rule_file(&path, MAX).context("Cannot open saved torrent peer rules")?;
        let mut bytes = Vec::new();
        file.take(MAX + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX
                && snapshot_id(&bytes) == id
                && bytes.len() >= 9
                && &bytes[..5] == b"DEPB1",
            "Saved torrent peer rules are damaged"
        );
        let n4 = u32::from_be_bytes(bytes[5..9].try_into()?) as usize;
        let data = &bytes[9..];
        ensure!(n4 <= data.len() / 8, "Invalid IPv4 peer rules");
        let (v4, v6) = data.split_at(n4 * 8);
        let (v6, remainder) = v6.as_chunks::<32>();
        ensure!(remainder.is_empty(), "Invalid IPv6 peer rules");
        ensure!(n4 + v6.len() <= MAX_ROWS, "Too many saved peer rules");
        let mut list = Self::default();
        for entry in v4.as_chunks::<8>().0 {
            list.v4.push((
                u32::from_be_bytes(entry[..4].try_into()?) as u128,
                u32::from_be_bytes(entry[4..].try_into()?) as u128,
            ));
        }
        for entry in v6 {
            list.v6.push((
                u128::from_be_bytes(entry[..16].try_into()?),
                u128::from_be_bytes(entry[16..].try_into()?),
            ));
        }
        for entries in [&list.v4, &list.v6] {
            ensure!(
                entries.iter().all(|&(a, b)| a <= b) && entries.windows(2).all(|w| w[0].1 < w[1].0),
                "Invalid saved peer range order"
            );
        }
        ensure!(
            !list.v4.is_empty() || !list.v6.is_empty(),
            "Saved torrent peer rules are empty"
        );
        Ok(list)
    }
}

pub fn snapshot_id(bytes: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(bytes);
    hash.finish().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn snapshot_path(folder: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        id.len() == 64
            && id
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        "Invalid torrent peer rule identifier"
    );
    Ok(folder.join(format!("peer-filter-{id}.bin")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::TempFolder;

    #[test]
    fn manual_ranges_include_both_edges_and_canonicalize_mapped_peers() {
        let list = FilterSettings {
            addresses: "192.0.2.7/30,192.0.2.8-192.0.2.9\n2001:db8::ff/126 ::ffff:198.51.100.9/120"
                .into(),
            ..Default::default()
        }
        .compile()
        .unwrap();
        for ip in [
            "192.0.2.4",
            "::ffff:192.0.2.9",
            "198.51.100.255",
            "2001:db8::fc",
            "2001:db8::ff",
        ] {
            assert!(list.blocks(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["192.0.2.3", "192.0.2.10", "2001:db8::100", "::1"] {
            assert!(!list.blocks(ip.parse().unwrap()), "{ip}");
        }
        for (rule, covered, excluded) in [
            ("0.0.0.0/0", "255.255.255.255", "::1"),
            (
                "::/0",
                "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
                "127.0.0.1",
            ),
        ] {
            let list = FilterSettings {
                addresses: rule.into(),
                ..Default::default()
            }
            .compile()
            .unwrap();
            assert!(
                list.blocks(covered.parse().unwrap()) && !list.blocks(excluded.parse().unwrap())
            );
        }
        for rule in [
            "host.test",
            "1.2.3.4/33",
            "::/129",
            "192.0.2.2-192.0.2.1",
            "::1-192.0.2.1",
            "::ffff:192.0.2.1/64",
        ] {
            assert!(
                FilterSettings {
                    addresses: rule.into(),
                    ..Default::default()
                }
                .compile()
                .is_err(),
                "{rule}"
            );
        }
    }

    #[test]
    fn country_csv_is_local_bounded_and_round_trips_an_integrity_checked_snapshot() {
        let dir = TempFolder::new();
        let csv = dir.path().join("country.csv");
        let settings = FilterSettings {
            addresses: "203.0.113.9".into(),
            countries: "my, DE".into(),
            country_csv: Some(csv.clone()),
            ..Default::default()
        };
        std::fs::write(&csv, "ip_start,ip_end,country\r\n\"192.0.2.0\",\"192.0.2.255\",\"MY\"\r\n2001:db8::,2001:db8::ffff,DE\n198.51.100.0,198.51.100.255,US\n").unwrap();
        let bytes = settings.compile().unwrap().snapshot();
        let id = snapshot_id(&bytes);
        let saved = snapshot_path(&dir.path(), &id).unwrap();
        std::fs::write(&saved, &bytes).unwrap();
        std::fs::remove_file(&csv).unwrap();
        let list = Blocklist::load(&dir.path(), &id).unwrap();
        assert_eq!(list.snapshot(), bytes);
        // A valid snapshot ID must not hide an incomplete final IPv6 range.
        let truncated = &bytes[..bytes.len() - 1];
        let short_id = snapshot_id(truncated);
        std::fs::write(snapshot_path(&dir.path(), &short_id).unwrap(), truncated).unwrap();
        assert!(Blocklist::load(&dir.path(), &short_id).is_err());
        for ip in [
            "203.0.113.9",
            "192.0.2.0",
            "::ffff:192.0.2.255",
            "2001:db8::ffff",
        ] {
            assert!(list.blocks(ip.parse().unwrap()));
        }
        assert!(!list.blocks("198.51.100.7".parse().unwrap()));
        assert!(settings.compile().is_err());
        std::fs::write(&saved, [0; 12]).unwrap();
        assert!(Blocklist::load(&dir.path(), &id).is_err());
        assert!(snapshot_path(&dir.path(), "../unrelated").is_err());
        for invalid in [
            "192.0.2.0,192.0.2.1,MY",
            "192.0.2.0,192.0.2.1,MY\ninvalid",
            "192.0.2.1,::1,DE",
            "1.2.3.9,1.2.3.8,DE",
            &"a".repeat(513),
        ] {
            std::fs::write(&csv, invalid).unwrap();
            assert!(settings.compile().is_err());
        }
    }

    #[test]
    fn plain_ip_csv_combines_with_country_and_manual_rules_and_rejects_partial_imports() {
        let dir = TempFolder::new();
        let ip = dir.path().join("block.csv");
        let country = dir.path().join("country.csv");
        std::fs::write(&country, "203.0.113.0,203.0.113.255,MY\n").unwrap();
        let cfg = FilterSettings {
            addresses: "::1".into(),
            ip_csv: Some(ip.clone()),
            countries: "MY".into(),
            country_csv: Some(country),
        };
        for csv in [
            "\u{feff}ip\r\n\"192.0.2.4/30\"\r\n2001:db8::2-2001:db8::4\n",
            "start_ip,end_ip\n192.0.2.4,192.0.2.7\n2001:db8::2,2001:db8::4",
        ] {
            std::fs::write(&ip, csv).unwrap();
            let list = cfg.compile().unwrap();
            for value in [
                "::1",
                "192.0.2.4",
                "::ffff:192.0.2.7",
                "2001:db8::4",
                "203.0.113.7",
            ] {
                assert!(list.blocks(value.parse().unwrap()), "{value}");
            }
            assert!(!list.blocks("192.0.2.8".parse().unwrap()));
        }
        for bad in [
            "ip\n",
            "ip\n192.0.2.1\nexample.com",
            "1.2.3.4,::1",
            "1.2.3.4,1.2.3.5,unexpected",
        ] {
            std::fs::write(&ip, bad).unwrap();
            assert!(cfg.compile().is_err());
        }
    }

    #[tokio::test]
    async fn an_explicit_or_discovered_blocked_peer_never_opens_an_outgoing_socket() {
        let rules = FilterSettings {
            addresses: "127.0.0.0/8".into(),
            ..Default::default()
        }
        .compile()
        .unwrap();
        let peers = crate::transport::Peers::new(
            Default::default(),
            false,
            None,
            true,
            Default::default(),
            None,
            rules,
        )
        .await
        .unwrap();
        for (addr, named) in [("127.0.0.2:6881", false), ("[::ffff:127.0.0.1]:6881", true)] {
            let addr = addr.parse().unwrap();
            let hash = librqbit_core::hash_id::Id20::new([1; 20]);
            assert!(
                peers
                    .connect(addr, hash, named)
                    .await
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("peer rules")
            );
            assert!(
                peers
                    .raw_connect(addr, true, named)
                    .await
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("peer rules")
            );
        }
    }
}
