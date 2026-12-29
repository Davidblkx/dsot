//! Asks one catalog after the other for the release of an album.

use super::score::{Hint, by_hint, by_search};
use super::{AlbumGroup, MatchDecision, ScoredCandidate};
use crate::catalog::{CatalogProvider, MUSICBRAINZ, ProviderChain};

/// Find the release of an album in the first catalog that has it. A MusicBrainz
/// id in the files is looked up before anything else.
///
/// Without a match, the candidates of all catalogs are returned.
pub async fn match_album_group_in_chain(
    group: &AlbumGroup,
    chain: &ProviderChain,
    min_confidence: f32,
) -> MatchDecision {
    let mut hinted = None;
    let mut providers = chain.providers();
    if let Some(musicbrainz) = providers.find(|provider| provider.name() == MUSICBRAINZ) {
        match by_hint(group, musicbrainz).await {
            Hint::Matched(decision) => return *decision,
            Hint::Candidate(release) => hinted = Some(*release),
            Hint::None => {}
        }
    }
    let mut failures = Failures::default();
    for provider in chain.providers() {
        let hinted = hinted.take_if(|_| provider.name() == MUSICBRAINZ);
        let pool = hinted.into_iter().collect();
        let decision = by_search(group, provider, pool, min_confidence).await;
        if matches!(decision, MatchDecision::Matched { .. }) {
            return decision;
        }
        failures.add(provider, decision);
    }
    failures.summarize()
}

#[derive(Default)]
struct Failures {
    candidates: Vec<ScoredCandidate>,
    is_ambiguous: bool,
    errors: Vec<String>,
}

impl Failures {
    fn add(&mut self, provider: &dyn CatalogProvider, decision: MatchDecision) {
        match decision {
            MatchDecision::Ambiguous { candidates } => {
                self.is_ambiguous = true;
                self.candidates.extend(candidates);
            }
            MatchDecision::Unmatched { candidates } => self.candidates.extend(candidates),
            MatchDecision::ProviderError(error) => {
                log::warn!("{} cannot be asked: {error}", provider.name());
                self.errors.push(error);
            }
            MatchDecision::Matched { .. } => {}
        }
    }

    fn summarize(self) -> MatchDecision {
        let mut candidates = self.candidates;
        if candidates.is_empty() && !self.errors.is_empty() {
            // The catalog that failed may well have the album.
            return MatchDecision::ProviderError(self.errors.join("; "));
        }
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        if self.is_ambiguous {
            MatchDecision::Ambiguous { candidates }
        } else {
            MatchDecision::Unmatched { candidates }
        }
    }
}
