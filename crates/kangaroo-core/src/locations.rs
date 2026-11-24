//! Turning a posting's free-text location into facts the filter can use.
//!
//! Ingestion calls [`normalize`] once and stores the result on the posting.
//! Filtering then compares those facts with the cities and radii the user chose
//! — it never re-parses the raw string, and it never calls a network service.
//! The city→coordinate lookup lives in [`crate::gazetteer`].

use crate::gazetteer::{self, Coords};

/// How much of a location we could actually identify.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    /// A city was matched in the gazetteer; coordinates are available.
    City,
    /// Only a province or state was named.
    Region,
    /// The posting says remote or anywhere; there is no physical location.
    Remote,
    /// Nothing in the string could be identified.
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Normalized {
    pub city: Option<String>,
    /// The province/state as the posting wrote it, when we found one.
    pub region: Option<String>,
    /// ISO code: `CA` or `US`.
    pub country: Option<String>,
    pub coords: Option<Coords>,
    pub remote: bool,
    pub confidence: Confidence,
}

impl Default for Normalized {
    fn default() -> Self {
        Self {
            city: None,
            region: None,
            country: None,
            coords: None,
            remote: false,
            confidence: Confidence::Unknown,
        }
    }
}

fn remote_token(token: &str) -> bool {
    let low = token.to_lowercase();
    [
        "remote",
        "work from home",
        "wfh",
        "anywhere",
        "virtual",
        "distributed",
    ]
    .iter()
    .any(|word| low.contains(word))
}

/// Normalize a raw location string. Country and region are resolved from the
/// tokens before a city is attempted, so "Richmond, BC" and "Richmond, VA" get
/// different coordinates.
pub fn normalize(raw: &str) -> Normalized {
    let mut out = Normalized::default();
    let tokens: Vec<String> = raw
        .split([',', '|', '(', ')', '-', '–', '/'])
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty())
        .collect();

    out.remote = tokens.iter().any(|token| remote_token(token));

    for token in &tokens {
        if let Some(code) = gazetteer::country_code(token) {
            out.country = Some(code.to_owned());
            break;
        }
    }
    let country = out.country.as_deref();
    for token in &tokens {
        if let Some(code) = gazetteer::region_code(token, country) {
            out.region = Some(token.clone());
            if out.country.is_none() {
                out.country = Some(
                    if code.chars().all(|c| c.is_ascii_digit()) {
                        "CA"
                    } else {
                        "US"
                    }
                    .to_owned(),
                );
            }
            break;
        }
    }
    let country = out.country.as_deref();
    let region = out.region.as_deref();

    for token in &tokens {
        if remote_token(token) || gazetteer::country_code(token).is_some() {
            continue;
        }
        if out
            .region
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(token))
        {
            continue;
        }
        if let Some(city) = gazetteer::resolve(token, region, country) {
            out.city = Some(city.name.to_owned());
            out.coords = Some(city.coords);
            out.country = Some(city.country.to_owned());
            out.confidence = Confidence::City;
            break;
        }
    }

    if out.confidence != Confidence::City {
        out.confidence = if out.region.is_some() {
            Confidence::Region
        } else if out.remote {
            Confidence::Remote
        } else {
            Confidence::Unknown
        };
    }
    out
}

/// Great-circle distance in kilometres.
pub fn distance_km(a: Coords, b: Coords) -> f64 {
    const EARTH_KM: f64 = 6371.0088;
    let lat1 = a.lat.to_radians();
    let lat2 = b.lat.to_radians();
    let dlat = lat2 - lat1;
    let dlon = (b.lon - a.lon).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_KM * h.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_canadian_city_resolves_with_coordinates() {
        let found = normalize("Vancouver, British Columbia, Canada");
        assert_eq!(found.confidence, Confidence::City);
        assert_eq!(found.city.as_deref(), Some("vancouver"));
        assert_eq!(found.country.as_deref(), Some("CA"));
        assert!(found.coords.is_some());
    }

    #[test]
    fn a_suburb_resolves_on_its_own() {
        let found = normalize("Burnaby, BC");
        assert_eq!(found.confidence, Confidence::City);
        assert_eq!(found.city.as_deref(), Some("burnaby"));
        assert_eq!(found.country.as_deref(), Some("CA"));
    }

    #[test]
    fn the_region_disambiguates_a_duplicate_name() {
        let bc = normalize("Richmond, BC, Canada");
        let va = normalize("Richmond, VA, United States");
        assert_eq!(bc.country.as_deref(), Some("CA"));
        assert_eq!(va.country.as_deref(), Some("US"));
        assert!(distance_km(bc.coords.unwrap(), va.coords.unwrap()) > 1000.0);
    }

    #[test]
    fn remote_is_recorded_without_a_city() {
        let found = normalize("Remote - Canada");
        assert!(found.remote);
        assert_eq!(found.confidence, Confidence::Remote);
        assert!(found.coords.is_none());
    }

    #[test]
    fn a_region_only_posting_is_not_a_city() {
        let found = normalize("Ontario, Canada");
        assert_eq!(found.confidence, Confidence::Region);
        assert!(found.coords.is_none());
    }

    #[test]
    fn distance_to_a_nearby_suburb_is_small() {
        let vancouver = normalize("Vancouver, BC").coords.unwrap();
        let burnaby = normalize("Burnaby, BC").coords.unwrap();
        let km = distance_km(vancouver, burnaby);
        assert!((5.0..25.0).contains(&km), "unexpected distance {km}");
    }
}
