//! Turns several artists into one.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::folded;
use crate::catalog::MUSICBRAINZ;
use crate::error::{DsotError, Result};
use crate::model::{
    Artist, ArtistAlias, EntityId, EntityKind, ExternalId, Mbid, Recording, ReleaseGroup,
    ReleaseGroupContributor,
};
use crate::storage::LibraryService;
use crate::storage::writes::Batch;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeArtistsRequest {
    /// The artist that stays.
    pub target_id: EntityId,
    /// Those that become part of it.
    pub source_ids: Vec<EntityId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MergeArtistsReport {
    pub target: Artist,
    pub merged_count: usize,
    pub aliases_added: usize,
    pub release_groups_moved: usize,
    pub recordings_moved: usize,
    pub external_ids_moved: usize,
    /// Albums of others that the artists took part in.
    pub contributions_moved: usize,
}

struct Merge<'a, 'b> {
    library: &'a LibraryService<'b>,
    batch: Batch,
    report: MergeArtistsReport,
    /// What the target is called by now.
    names: HashSet<String>,
    /// Its ids by now, with their providers.
    ids: HashSet<(String, String)>,
}

impl LibraryService<'_> {
    /// Move everything of some artists to another one, which also gets their
    /// names as aliases. All of it is saved, or nothing. Files on disk stay as
    /// they are.
    pub fn merge_artists(&mut self, request: &MergeArtistsRequest) -> Result<MergeArtistsReport> {
        let (target, sources) = self.artists_to_merge(request)?;
        let merge = Merge::new(self, target)?;
        let (batch, report) = merge.run(sources)?;
        self.save(batch)?;
        Ok(report)
    }

    fn artists_to_merge(&self, request: &MergeArtistsRequest) -> Result<(Artist, Vec<Artist>)> {
        let invalid = |message: &str| Err(DsotError::InvalidInput(message.to_string()));
        if request.source_ids.is_empty() {
            return invalid("choose at least one artist to merge into the other one");
        }
        if request.source_ids.contains(&request.target_id) {
            return invalid("an artist cannot be merged into itself");
        }
        let target = self.require(request.target_id)?;
        let mut seen = HashSet::new();
        let sources = request.source_ids.iter().filter(|id| seen.insert(**id));
        let sources = sources.map(|id| self.require(*id));
        Ok((target, sources.collect::<Result<_>>()?))
    }
}

impl<'a, 'b> Merge<'a, 'b> {
    fn new(library: &'a LibraryService<'b>, target: Artist) -> Result<Self> {
        let mut names = HashSet::from([folded(&target.name)]);
        let aliases = library.aliases_of(target.id)?;
        names.extend(aliases.iter().map(|alias| folded(&alias.name)));
        let ids = library.external_ids_of(&EntityKind::Artist, target.id)?;
        Ok(Self {
            library,
            batch: Batch::default(),
            report: MergeArtistsReport {
                target,
                merged_count: 0,
                aliases_added: 0,
                release_groups_moved: 0,
                recordings_moved: 0,
                external_ids_moved: 0,
                contributions_moved: 0,
            },
            names,
            ids: ids
                .into_iter()
                .map(|x| (x.provider, x.external_id))
                .collect(),
        })
    }

    fn run(mut self, sources: Vec<Artist>) -> Result<(Batch, MergeArtistsReport)> {
        self.move_contributions(&sources)?;
        for source in sources {
            self.fill_target(&source);
            self.add_names(&source)?;
            self.move_works(source.id)?;
            self.move_ids(&source)?;
            self.batch.delete::<Artist>(source.id);
            self.report.merged_count += 1;
        }
        self.batch.put(self.library, &self.report.target)?;
        Ok((self.batch, self.report))
    }

    fn fill_target(&mut self, source: &Artist) {
        let target = &mut self.report.target;
        target.mbid = target.mbid.or(source.mbid);
        let known = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
        target.sort_name = known(&target.sort_name).or_else(|| known(&source.sort_name));
        target.disambiguation =
            known(&target.disambiguation).or_else(|| known(&source.disambiguation));
    }

    fn add_names(&mut self, source: &Artist) -> Result<()> {
        let target = self.report.target.id;
        if self.names.insert(folded(&source.name)) {
            let alias = ArtistAlias::new(target, source.name.trim());
            self.batch.put(self.library, &alias)?;
            self.report.aliases_added += 1;
        }
        for mut alias in self.library.aliases_of(source.id)? {
            if self.names.insert(folded(&alias.name)) {
                alias.artist_id = target;
                self.batch.put(self.library, &alias)?;
                self.report.aliases_added += 1;
            } else {
                self.batch.delete::<ArtistAlias>(alias.id);
            }
        }
        Ok(())
    }

    fn move_works(&mut self, source: EntityId) -> Result<()> {
        let target = self.report.target.id;
        for mut group in self.library.release_groups_of(source)? {
            group.artist_id = target;
            self.batch.put::<ReleaseGroup>(self.library, &group)?;
            self.report.release_groups_moved += 1;
        }
        let filter = "artist_id = ?1 AND deleted = 0";
        for mut recording in self.library.select::<Recording>(filter, &[&source])? {
            recording.artist_id = Some(target);
            self.batch.put(self.library, &recording)?;
            self.report.recordings_moved += 1;
        }
        Ok(())
    }

    /// Afterwards the target contributes to an album once, and to none of its
    /// own albums.
    fn move_contributions(&mut self, sources: &[Artist]) -> Result<()> {
        let target = self.report.target.id;
        let merged = std::iter::once(target).chain(sources.iter().map(|source| source.id));
        let merged: Vec<_> = merged.collect();
        let mut albums = HashSet::new();
        for artist in &merged {
            for mut link in self.library.contributions_of(*artist)? {
                let album: Option<ReleaseGroup> = self.library.get(link.release_group_id)?;
                let is_own = album.is_some_and(|album| merged.contains(&album.artist_id));
                if is_own || !albums.insert(link.release_group_id) {
                    self.batch.delete::<ReleaseGroupContributor>(link.id);
                } else if link.artist_id != target {
                    link.artist_id = target;
                    self.batch.put(self.library, &link)?;
                    self.report.contributions_moved += 1;
                }
            }
        }
        Ok(())
    }

    fn move_ids(&mut self, source: &Artist) -> Result<()> {
        for id in self
            .library
            .external_ids_of(&EntityKind::Artist, source.id)?
        {
            self.batch.delete::<ExternalId>(id.id);
            self.add_id(id.provider, id.external_id)?;
        }
        // There is only room for one MBID, but files may name the other one.
        match source.mbid {
            Some(mbid) if self.report.target.mbid != Some(mbid) => self.add_mbid(mbid),
            _ => Ok(()),
        }
    }

    fn add_mbid(&mut self, mbid: Mbid) -> Result<()> {
        self.add_id(MUSICBRAINZ.to_string(), mbid.to_string())
    }

    fn add_id(&mut self, provider: String, external_id: String) -> Result<()> {
        if !self.ids.insert((provider.clone(), external_id.clone())) {
            return Ok(());
        }
        let target = self.report.target.id;
        let id = ExternalId::new(EntityKind::Artist, target, provider, external_id);
        self.batch.put(self.library, &id)?;
        self.report.external_ids_moved += 1;
        Ok(())
    }
}
