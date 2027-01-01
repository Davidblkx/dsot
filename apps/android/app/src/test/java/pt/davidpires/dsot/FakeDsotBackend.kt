package pt.davidpires.dsot

import java.io.File
import java.util.concurrent.CountDownLatch
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.ffi.AlbumSummary
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.ArtistDiscography
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.CacheStats
import pt.davidpires.dsot.ffi.CatalogArtist
import pt.davidpires.dsot.ffi.CatalogArtistDetails
import pt.davidpires.dsot.ffi.CatalogArtistSearchReport
import pt.davidpires.dsot.ffi.CatalogEdition
import pt.davidpires.dsot.ffi.CatalogHit
import pt.davidpires.dsot.ffi.CatalogProvider
import pt.davidpires.dsot.ffi.CatalogSearchReport
import pt.davidpires.dsot.ffi.Composer
import pt.davidpires.dsot.ffi.ComposerDetails
import pt.davidpires.dsot.ffi.ComposerSummary
import pt.davidpires.dsot.ffi.DanglingFile
import pt.davidpires.dsot.ffi.DanglingFilesReport
import pt.davidpires.dsot.ffi.DeleteDanglingReport
import pt.davidpires.dsot.ffi.DeviceInfo
import pt.davidpires.dsot.ffi.DuplicateArtistGroup
import pt.davidpires.dsot.ffi.EditionCandidate
import pt.davidpires.dsot.ffi.EditionCandidatesReport
import pt.davidpires.dsot.ffi.EnrichArtistReport
import pt.davidpires.dsot.ffi.EnrichArtistRequest
import pt.davidpires.dsot.ffi.FfiCreateGitHubIssue
import pt.davidpires.dsot.ffi.FfiCreatedGitHubIssue
import pt.davidpires.dsot.ffi.FfiException
import pt.davidpires.dsot.ffi.FfiGitHubStatus
import pt.davidpires.dsot.ffi.FfiMirrorReport
import pt.davidpires.dsot.ffi.FfiMirrorStatus
import pt.davidpires.dsot.ffi.FfiPreparedTrack
import pt.davidpires.dsot.ffi.FileSummary
import pt.davidpires.dsot.ffi.ImportReport
import pt.davidpires.dsot.ffi.ImportRequest
import pt.davidpires.dsot.ffi.ImportedAlbum
import pt.davidpires.dsot.ffi.ImportedRelease
import pt.davidpires.dsot.ffi.InboxItem
import pt.davidpires.dsot.ffi.InboxStatus
import pt.davidpires.dsot.ffi.ListItem
import pt.davidpires.dsot.ffi.LocalDataSummary
import pt.davidpires.dsot.ffi.LoopMode
import pt.davidpires.dsot.ffi.MatchConfidence
import pt.davidpires.dsot.ffi.MergeArtistsReport
import pt.davidpires.dsot.ffi.OrganizeReport
import pt.davidpires.dsot.ffi.PairedDevice
import pt.davidpires.dsot.ffi.PlannedMove
import pt.davidpires.dsot.ffi.Problem
import pt.davidpires.dsot.ffi.PruneReport
import pt.davidpires.dsot.ffi.Recording
import pt.davidpires.dsot.ffi.RecordingDetails
import pt.davidpires.dsot.ffi.Release
import pt.davidpires.dsot.ffi.ReleaseDetails
import pt.davidpires.dsot.ffi.ReleaseGroup
import pt.davidpires.dsot.ffi.ReleaseGroupDetails
import pt.davidpires.dsot.ffi.ReleaseGroupPatch
import pt.davidpires.dsot.ffi.ScanReport
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ffi.StartQueueRequest
import pt.davidpires.dsot.ffi.StorageStatus
import pt.davidpires.dsot.ffi.SyncOutcome
import pt.davidpires.dsot.ffi.SyncStats
import pt.davidpires.dsot.ffi.TaskInfo
import pt.davidpires.dsot.ffi.TaskKind
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.ffi.Track
import pt.davidpires.dsot.ffi.TrackMatch
import pt.davidpires.dsot.ffi.VirtualEditionPreview
import pt.davidpires.dsot.ffi.VirtualTrackInput

/** A small library in memory: "Trust" and "Hey What" by Low, and Björk without releases. */
class FakeDsotBackend : DsotBackend {
    /** What was asked for, if a test needs to know. */
    val calls = mutableListOf<String>()

    /** Thrown by everything while it is set. */
    var failure: Exception? = null
    var isClosed = false

    val artists = mutableListOf(
        Artist("low", "Low", null, "US band"),
        Artist("bjork", "Björk", "Bjork", null),
    )
    val groups = mutableListOf(
        ReleaseGroup("trust-group", "low", "Trust", "album"),
        ReleaseGroup("hey-group", "low", "Hey What", "album"),
    )
    val releases = mutableListOf(
        release("trust", "trust-group", "Trust", "2002-09-24"),
        release("hey", "hey-group", "Hey What", "2021"),
    )
    val tracks = mutableListOf(
        track("t1", "trust", 1u, "Canada", null),
        track("t2", "trust", 2u, "Candy Girl", "Low & Friends"),
        track("t3", "trust", 3u, "Time Is the Diamond", null).copy(playableAssetId = null),
    )
    val composers = mutableListOf(Composer("satie", "Satie", "Satie, Erik"))

    /** The ids of composers and artists for each album. */
    val composerLinks = mutableMapOf<String, List<String>>()
    val contributorLinks = mutableMapOf<String, List<String>>()
    val inbox = mutableListOf(InboxItem("i1", "note", "Buy tickets", InboxStatus.PENDING, null, null))
    var online = false
    var paired = listOf(PairedDevice("abc", "Laptop", null))
    var config = """{"config":{},"warnings":[]}"""
    /** Of a library that pairing would replace. */
    var losing: LocalDataSummary? = null
    var dangling = listOf(DanglingFile("default", "old/a.mp3", 2048u))
    var mirror = FfiMirrorStatus(
        listOf("default"), false, null, 0u, 1u, listOf("Laptop"), emptyList(), 0u, null,
    )
    var importProblem: Problem? = null
    var github = FfiGitHubStatus(configured = true, repo = "me/music", logFileAvailable = true)
    val reports = mutableListOf<FfiCreateGitHubIssue>()
    val enriched = mutableListOf<EnrichArtistRequest>()
    val tasks = mutableListOf<TaskInfo>()

    /** What there is to play. */
    var audio = File("/music/canada.flac")

    /** Lets the next track wait until it is counted down. */
    @Volatile
    var download: CountDownLatch? = null

    val lists = FakeLists(::listItem) { release ->
        tracks.filter { it.releaseId == release }.map { it.recordingId }
    }

    private fun listItem(recording: String, id: String): ListItem {
        val track = tracks.find { it.recordingId == recording }.found()
        val release = releases.find { it.id == track.releaseId }
        return ListItem(
            id, recording, track.title, track.artist ?: "Low", release?.id, release?.title,
            track.durationMs, track.playableAssetId != null,
        )
    }

    private fun <T> call(name: String, answer: () -> T): T {
        failure?.let { throw it }
        calls += name
        return answer()
    }

    private fun <T> T?.found(): T = this ?: throw FfiException.NotFound("not found")

    override fun coreVersion() = call("coreVersion") { "1.2.3" }

    override fun close() {
        isClosed = true
    }

    override fun listArtists() = call("listArtists") { artists.map(::summary) }

    private fun summary(artist: Artist): ArtistSummary {
        val own = groups.filter { it.artistId == artist.id }.map { it.id }
        val count = releases.count { it.releaseGroupId in own }.toUInt()
        return ArtistSummary(artist.id, artist.name, artist.sortName, artist.disambiguation, count)
    }

    override fun duplicateArtistGroups() = call("duplicateArtistGroups") {
        artists.groupBy { it.name.lowercase().filter(Char::isLetter) }.filterValues { it.size > 1 }
            .map { (key, same) -> DuplicateArtistGroup(key, same.map(::summary)) }
    }

    override fun mergeArtists(targetId: String, sourceIds: List<String>) =
        call("mergeArtists $targetId $sourceIds") {
            val target = artists.find { it.id == targetId }.found()
            artists.removeIf { it.id in sourceIds }
            groups.replaceAll { if (it.artistId in sourceIds) it.copy(artistId = targetId) else it }
            MergeArtistsReport(target, sourceIds.size.toUInt(), 1u, 0u, 0u, 0u, 0u)
        }

    override fun searchCatalogArtists(query: String, provider: String?, limit: UInt?) =
        call("searchCatalogArtists $query $provider") {
            val hit = CatalogArtist("musicbrainz", "mb-low", "Low", "slowcore band")
            CatalogArtistSearchReport(listOf(hit), listOf(Problem("discogs", "timed out")))
        }

    override fun lookupCatalogArtist(provider: String, externalId: String) =
        call("lookupCatalogArtist $provider $externalId") {
            CatalogArtistDetails(
                provider, externalId, "Low", "Low, The", "slowcore band", "mb-low", listOf("low", "LOW (US)"),
            )
        }

    override fun enrichArtist(id: String, request: EnrichArtistRequest) = call("enrichArtist $id") {
        enriched += request
        EnrichArtistReport(artists.find { it.id == id }.found(), 0u, false)
    }

    override fun tasks() = call("tasks") { tasks.toList() }

    override fun cancelTask(id: ULong) = call("cancelTask $id") {
        tasks.replaceAll { if (it.id == id) it.copy(cancellable = false) else it }
        true
    }

    override fun clearFinishedTasks() = call("clearFinishedTasks") {
        val count = tasks.size
        tasks.removeIf { it.status != TaskStatus.RUNNING }
        (count - tasks.size).toUInt()
    }

    override fun getArtist(id: String) = call("getArtist $id") {
        val artist = artists.find { it.id == id }.found()
        ArtistDetails(artist, listOf("Alias of ${artist.name}"), groups.filter { it.artistId == id }, discography(id))
    }

    private fun summary(group: ReleaseGroup): AlbumSummary {
        val own = editions(group.id)
        val default = own.find { it.id == group.defaultReleaseId } ?: own.singleOrNull()
        return AlbumSummary(
            id = group.id,
            title = group.title,
            artistId = group.artistId,
            artistName = artists.find { it.id == group.artistId }?.name.orEmpty(),
            primaryType = group.primaryType,
            releaseCount = own.size.toUInt(),
            effectiveReleaseId = default?.id,
            effectiveYear = group.firstReleaseYear ?: own.firstOrNull()?.releaseDate?.take(4)?.toInt(),
            composers = composersOf(group.id),
        )
    }

    private fun editions(group: String) =
        releases.filter { it.releaseGroupId == group }.sortedBy { it.releaseDate }

    private fun composersOf(group: String) =
        composers.filter { it.id in composerLinks[group].orEmpty() }

    private fun contributorsOf(group: String) =
        artists.filter { it.id in contributorLinks[group].orEmpty() }

    private fun discography(artist: String): ArtistDiscography {
        val own = groups.filter { it.artistId == artist }.map(::summary)
        val (live, others) = own.partition { it.primaryType == "live" }
        val guest = groups.filter { artist in contributorLinks[it.id].orEmpty() }.map(::summary)
        return ArtistDiscography(albums = others, liveAlbums = live, appearsOn = guest)
    }

    override fun listAlbums() = call("listAlbums") { groups.map(::summary) }

    override fun getReleaseGroup(id: String) = call("getReleaseGroup $id") {
        val group = groups.find { it.id == id }.found()
        val album = summary(group)
        ReleaseGroupDetails(
            group, artists.find { it.id == group.artistId }, editions(id), album.effectiveReleaseId,
            album.effectiveYear, composersOf(id), contributorsOf(id),
        )
    }

    override fun updateReleaseGroup(id: String, patch: ReleaseGroupPatch) =
        call("updateReleaseGroup $id") {
            val index = groups.indexOfFirst { it.id == id }
            val old = groups[index]
            groups[index] = old.copy(
                title = patch.title ?: old.title,
                primaryType = patch.primaryType ?: old.primaryType,
                firstReleaseYear = (patch.firstReleaseYear ?: old.firstReleaseYear)
                    .takeUnless { patch.clearFirstReleaseYear },
                defaultReleaseId = (patch.defaultReleaseId ?: old.defaultReleaseId)
                    .takeUnless { patch.clearDefaultRelease },
            )
            groups[index]
        }

    override fun setAlbumComposers(id: String, composerIds: List<String>) =
        call("setAlbumComposers $id $composerIds") {
            composerLinks[id] = composerIds
            composersOf(id)
        }

    override fun addAlbumContributor(id: String, artistId: String) =
        call("addAlbumContributor $id $artistId") {
            contributorLinks[id] = contributorLinks[id].orEmpty() + artistId
            contributorsOf(id)
        }

    override fun removeAlbumContributor(id: String, artistId: String) =
        call("removeAlbumContributor $id $artistId") {
            contributorLinks[id] = contributorLinks[id].orEmpty() - artistId
            contributorsOf(id)
        }

    private fun albumsBy(composer: String) =
        groups.filter { composer in composerLinks[it.id].orEmpty() }.map(::summary)

    override fun listComposers() = call("listComposers") {
        composers.map { ComposerSummary(it, albumsBy(it.id).size.toUInt()) }
    }

    override fun getComposer(id: String) = call("getComposer $id") {
        ComposerDetails(composers.find { it.id == id }.found(), albumsBy(id))
    }

    override fun createComposer(name: String, sortName: String?, disambiguation: String?) =
        call("createComposer $name") {
            Composer("new", name, sortName, disambiguation).also { composers += it }
        }

    override fun updateComposer(id: String, name: String?, sortName: String?, disambiguation: String?) =
        call("updateComposer $id $name '$sortName' '$disambiguation'") {
            composers.find { it.id == id }.found()
        }

    override fun deleteComposer(id: String) =
        call("deleteComposer $id") { check(composers.removeIf { it.id == id }) }

    override fun editionCandidates(releaseId: String) = call("editionCandidates $releaseId") {
        val candidate = { id: String, date: String?, isHere: Boolean ->
            EditionCandidate("musicbrainz", id, "Trust", date, "US", 2u, "CD", null, isHere)
        }
        val found = listOf(candidate("m1", "2002-09-24", false), candidate("m2", "2012", true))
        EditionCandidatesReport(found, listOf(Problem("discogs", "needs a token")))
    }

    override fun previewVirtualEdition(releaseId: String, provider: String, externalId: String) =
        call("previewVirtualEdition $releaseId $provider $externalId") {
            val edition =
                CatalogEdition(provider, externalId, "Trust", null, "2002-09-24", "US", "CD", null, null)
            val matches = listOf(
                TrackMatch(1u, 1u, "Canada", 200_000u, "t1-recording", MatchConfidence.EXACT),
                TrackMatch(1u, 2u, "Amazing Grace", null, null, MatchConfidence.UNMATCHED),
            )
            VirtualEditionPreview(edition, tracks.filter { it.releaseId == releaseId }, matches)
        }

    override fun createVirtualEdition(
        releaseId: String,
        edition: CatalogEdition,
        tracks: List<VirtualTrackInput>,
        setAsDefault: Boolean,
    ) = call("createVirtualEdition $releaseId ${tracks.map { it.recordingId }} $setAsDefault") {
        val source = releases.find { it.id == releaseId }.found()
        val new = source.copy(
            id = "virtual", title = edition.title, country = edition.country,
            derivedFromReleaseId = releaseId,
        )
        releases += new
        if (setAsDefault) {
            groups.replaceAll { if (it.id == new.releaseGroupId) it.copy(defaultReleaseId = new.id) else it }
        }
        details(new)
    }

    private fun details(release: Release): ReleaseDetails {
        val group = groups.first { it.id == release.releaseGroupId }
        return ReleaseDetails(
            release = release,
            artist = artists.find { it.id == group.artistId },
            tracks = tracks.filter { it.releaseId == release.id },
            releaseGroup = group,
            editions = editions(group.id),
            derivedFrom = releases.find { it.id == release.derivedFromReleaseId },
            composers = composersOf(group.id),
            contributors = contributorsOf(group.id),
        )
    }

    override fun createArtist(name: String, sortName: String?, disambiguation: String?) =
        call("createArtist $name") {
            Artist("new", name, sortName, disambiguation).also { artists += it }
        }

    override fun updateArtist(id: String, name: String?, sortName: String?, disambiguation: String?) =
        call("updateArtist $id $name '$sortName' '$disambiguation'") {
            artists.find { it.id == id }.found()
        }

    override fun deleteArtist(id: String) =
        call("deleteArtist $id") { check(artists.removeIf { it.id == id }) }

    override fun addArtistAlias(id: String, name: String) = call("addArtistAlias $id $name") {}

    override fun listReleaseGroups(artistId: String?) = call("listReleaseGroups") {
        groups.filter { artistId == null || it.artistId == artistId }
    }

    override fun listReleases(artistId: String?, releaseGroupId: String?) = call("listReleases") {
        val own = groups.filter { artistId == null || it.artistId == artistId }.map { it.id }
        releases.filter {
            it.releaseGroupId in own && (releaseGroupId ?: it.releaseGroupId) == it.releaseGroupId
        }
    }

    override fun getRelease(id: String) = call("getRelease $id") {
        details(releases.find { it.id == id }.found())
    }

    override fun deleteRelease(id: String) =
        call("deleteRelease $id") { check(releases.removeIf { it.id == id }) }

    override fun getRecording(id: String) = call("getRecording $id") {
        val track = tracks.find { it.recordingId == id }.found()
        val recording = Recording(id, track.title, track.durationMs)
        RecordingDetails(recording, artists[0], releases.filter { it.id == track.releaseId }, track.playableAssetId)
    }

    /** Without what is only known for the tracks of a release, like the real one. */
    override fun listTracks(releaseId: String?) = call("listTracks") {
        tracks.filter { releaseId == null || it.releaseId == releaseId }
            .map { it.copy(durationMs = null, artist = null, playableAssetId = null) }
    }

    override fun search(query: String) = call("search $query") {
        val matches = { text: String -> text.contains(query, ignoreCase = true) }
        SearchResults(
            artists.filter { matches(it.name) },
            groups.filter { matches(it.title) },
            releases.filter { matches(it.title) },
            tracks.filter { matches(it.title) }.map { Recording(it.recordingId, it.title, null) },
            tracks.filter { matches(it.title) }.map { it.copy(durationMs = null, artist = null, playableAssetId = null) },
            tracks.filter { it.playableAssetId != null }.map { it.recordingId },
            composers.filter { matches(it.name) },
            lists.playlists.values.map { it.playlist }.filter { matches(it.name) },
        )
    }

    override fun catalogProviders() = call("catalogProviders") {
        listOf(
            CatalogProvider("deezer", true, null),
            CatalogProvider("discogs", false, "needs a token"),
        )
    }

    override fun catalogSearch(query: String, artist: String?, provider: String?, limit: UInt?) =
        call("catalogSearch $query $artist $provider") {
            val hit = CatalogHit("deezer:1", "deezer", "Trust", "Low", "2002-09-24", 13u)
            CatalogSearchReport(listOf(hit), listOf(Problem("musicbrainz", "timed out")))
        }

    override fun catalogImport(releaseRef: String) = call("catalogImport $releaseRef") {
        ImportedRelease(releases[0], artists[0], 13u)
    }

    override fun listInbox(status: InboxStatus?) =
        call("listInbox $status") { inbox.filter { status == null || it.status == status } }

    override fun createInbox(kind: String, content: String) = call("createInbox $kind $content") {
        InboxItem("i2", kind, content, InboxStatus.PENDING, null, null).also { inbox += it }
    }

    private fun move(id: String, status: InboxStatus, target: String? = null): InboxItem {
        val index = inbox.indexOfFirst { it.id == id }
        inbox[index] = inbox[index].copy(status = status, resolvedId = target)
        return inbox[index]
    }

    override fun resolveInbox(id: String, targetId: String) =
        call("resolveInbox $id $targetId") { move(id, InboxStatus.RESOLVED, targetId) }

    override fun failInbox(id: String) = call("failInbox $id") { move(id, InboxStatus.FAILED) }

    override fun reopenInbox(id: String) = call("reopenInbox $id") { move(id, InboxStatus.PENDING) }

    override fun deleteInbox(id: String) =
        call("deleteInbox $id") { check(inbox.removeIf { it.id == id }) }

    override fun storageStatus() = call("storageStatus") {
        listOf(
            StorageStatus("default", "local", 0u, true, false, "/music", null, 2u, true, 1u),
            StorageStatus("nas", "local", 1u, false, false, "/nas", "not mounted", null, false, null),
        )
    }

    override fun storageScan(volumes: List<String>, forcePrune: Boolean) =
        call("storageScan $volumes $forcePrune") {
            ScanReport(listOf("default"), emptyList(), 2u, 1u, 0u, 1u, 0u, 0u, emptyList())
        }

    override fun storageOrganize(volume: String, dryRun: Boolean, writeTags: Boolean) =
        call("storageOrganize $volume $dryRun $writeTags") {
            val moves = listOf(PlannedMove("a.flac", "Low/Trust/1-01 - Canada.flac"))
            OrganizeReport(if (dryRun) 0u else 1u, 1u, moves, 0u, emptyList())
        }

    override fun importDirectory(request: ImportRequest) = call("importDirectory $request") {
        val album = ImportedAlbum("Trust", "Low", "trust", 2u, 0u)
        ImportReport(request.dryRun, listOf(album), emptyList(), listOfNotNull(importProblem))
    }

    override fun mirrorStatus() = call("mirrorStatus") { mirror }

    override fun mirrorNow(volume: String?) = call("mirrorNow $volume") {
        mirror = mirror.copy(completed = 1u, pending = 0u, bytesTransferred = 2048u, lastRunMs = 1)
        FfiMirrorReport(listOf("default"), 1u, 2u, 2048u, emptyList(), emptyList(), false)
    }

    override fun findDanglingFiles(volume: String?) = call("findDanglingFiles $volume") {
        DanglingFilesReport(dangling, dangling.sumOf { it.sizeBytes }, emptyList())
    }

    override fun deleteDanglingFiles(files: List<DanglingFile>) =
        call("deleteDanglingFiles ${files.map { it.relativePath }}") {
            dangling = dangling - files.toSet()
            DeleteDanglingReport(files.size.toUInt(), files.sumOf { it.sizeBytes }, emptyList())
        }

    override fun listFiles(volume: String?, recordingId: String?): List<FileSummary> =
        call("listFiles") { emptyList() }

    override fun cacheStats() = call("cacheStats") { CacheStats(3u, 2048u, 0u, 4096u) }

    override fun cachePrune() = call("cachePrune") { PruneReport(1u, 1024u, emptyList()) }

    override fun deviceInfo() =
        call("deviceInfo") { DeviceInfo("Fold", "xyz", online, emptyList()) }

    override fun listDevices() = call("listDevices") { paired }

    override fun startNetwork() = call("startNetwork") { online = true }

    override fun stopNetwork() = call("stopNetwork") { online = false }

    override fun createPairingTicket() = call("createPairingTicket") { "ticket" }

    override fun pairDevice(ticket: String, replace: Boolean) = call("pairDevice $ticket $replace") {
        if (!replace) losing?.let { throw FfiException.LibraryNotEmpty("has a library", it) }
        losing = null
        SyncOutcome(paired[0], SyncStats(1u, 2u), null)
    }

    override fun unpairDevice(endpointId: String) =
        call("unpairDevice $endpointId") { paired = paired.filter { it.endpointId != endpointId } }

    override fun syncNow(target: String?) = call("syncNow $target") {
        listOf(SyncOutcome(paired[0], null, "offline"))
    }

    override fun githubStatus() = call("githubStatus") { github }

    override fun createGithubIssue(request: FfiCreateGitHubIssue) = call("createGithubIssue") {
        reports += request
        FfiCreatedGitHubIssue(42u, "https://github.com/me/music/issues/42")
    }

    private fun prepared(track: Track): FfiPreparedTrack {
        download?.await()
        return FfiPreparedTrack(
            track.playableAssetId ?: throw FfiException.Unavailable("no device has this file"),
            track.recordingId, track.title, "Low", track.releaseId, "Trust", "flac", "audio/flac",
            audio.path, track.durationMs, 12u,
        )
    }

    override fun preparePlayback(assetId: String) = call("preparePlayback $assetId") {
        prepared(tracks.find { it.playableAssetId == assetId }.found())
    }

    override fun prepareRecordingPlayback(recordingId: String) =
        call("prepareRecordingPlayback $recordingId") {
            prepared(tracks.find { it.recordingId == recordingId }.found())
        }

    override fun cancelPlaybackPreparation() {
        calls += "cancelPlaybackPreparation"
        download?.countDown()
    }

    override fun listPlaylists() = call("listPlaylists") { lists.summaries() }

    override fun getPlaylist(id: String) = call("getPlaylist $id") { lists.playlist(id) }

    override fun createPlaylist(name: String, description: String?, recordingIds: List<String>) =
        call("createPlaylist $name $description $recordingIds") {
            lists.create(name, description, recordingIds)
        }

    override fun updatePlaylist(id: String, name: String?, description: String?) =
        call("updatePlaylist $id $name '$description'") { lists.rename(id, name, description) }

    override fun deletePlaylist(id: String) =
        call("deletePlaylist $id") { checkNotNull(lists.playlists.remove(id)).let {} }

    override fun duplicatePlaylist(id: String, name: String?) = call("duplicatePlaylist $id") {
        val old = lists.playlist(id)
        val copy = name ?: "${old.playlist.name} (copy)"
        lists.create(copy, old.playlist.description, old.items.map { it.recordingId })
    }

    override fun addToPlaylist(id: String, recordingIds: List<String>) =
        call("addToPlaylist $id $recordingIds") { lists.add(id, recordingIds) }

    override fun addReleaseToPlaylist(id: String, releaseId: String) =
        call("addReleaseToPlaylist $id $releaseId") {
            lists.add(id, tracks.filter { it.releaseId == releaseId }.map { it.recordingId })
        }

    override fun removePlaylistItem(id: String, itemId: String) =
        call("removePlaylistItem $id $itemId") { lists.remove(id, itemId) }

    override fun reorderPlaylistItem(id: String, itemId: String, newIndex: UInt) =
        call("reorderPlaylistItem $id $itemId $newIndex") { lists.move(id, itemId, newIndex) }

    override fun listQueues() = call("listQueues") { lists.queueSummaries() }

    override fun activeQueue() = call("activeQueue") { lists.activeId?.let(lists::queue) }

    override fun getQueue(id: String) = call("getQueue $id") { lists.queue(id) }

    override fun startQueue(request: StartQueueRequest) = call("startQueue") { lists.start(request) }

    override fun enqueue(recordingIds: List<String>, next: Boolean) =
        call("enqueue $recordingIds $next") { lists.enqueue(recordingIds, next) }

    override fun resumeQueue(id: String) = call("resumeQueue $id") {
        lists.queue(id)
        lists.activeId = id
        lists.queue(id)
    }

    override fun removeQueueItem(id: String, itemId: String) = call("removeQueueItem $id $itemId") {
        lists.edit(id) { old -> old.copy(items = old.items.filter { it.id != itemId }) }
    }

    override fun reorderQueueItem(id: String, itemId: String, newIndex: UInt) =
        call("reorderQueueItem $id $itemId $newIndex") { lists.moveInQueue(id, itemId, newIndex) }

    override fun shuffleQueue(id: String) = call("shuffleQueue $id") { lists.shuffle(id) }

    override fun setQueueLoop(id: String, mode: LoopMode) = call("setQueueLoop $id $mode") {
        lists.edit(id) { it.copy(queue = it.queue.copy(loopMode = mode)) }
    }

    override fun setActiveQueueItem(id: String, itemId: String) =
        call("setActiveQueueItem $id $itemId") { lists.edit(id) { it.copy(activeItemId = itemId) } }

    override fun nextQueueItem(id: String, from: String?, ended: Boolean) =
        call("nextQueueItem $id $from $ended") { lists.step(id, from, ended, forward = true) }

    override fun previousQueueItem(id: String, from: String?) =
        call("previousQueueItem $id $from") { lists.step(id, from, ended = false, forward = false) }

    override fun syncQueueToPlaylist(id: String, playlistId: String) =
        call("syncQueueToPlaylist $id $playlistId") { lists.sync(id, playlistId) }

    override fun saveQueueAsPlaylist(id: String, name: String) = call("saveQueueAsPlaylist $id $name") {
        lists.create(name, null, lists.queue(id).items.map { it.recordingId })
    }

    override fun deleteQueue(id: String) = call("deleteQueue $id") {
        checkNotNull(lists.queues.remove(id))
        if (lists.activeId == id) lists.activeId = null
    }

    override fun getConfigJson() = call("getConfigJson") { config }

    override fun patchConfigJson(patchJson: String) = call("patchConfigJson $patchJson") { config }
}

/** A scan of 4 files, of which 1 is done. */
fun task(id: ULong, status: TaskStatus = TaskStatus.RUNNING, error: String? = null) = TaskInfo(
    id = id,
    kind = TaskKind.SCAN,
    title = "Scan $id",
    status = status,
    completed = 1u,
    total = 4u,
    unit = "files",
    detail = "a.flac",
    bytesTransferred = 2048u,
    cancellable = status == TaskStatus.RUNNING,
    startedAtMs = 1_000,
    finishedAtMs = if (status == TaskStatus.RUNNING) null else 66_000,
    error = error,
)

private fun release(id: String, group: String, title: String, date: String) =
    Release(id, group, title, date, null, null, null)

private fun track(id: String, release: String, position: UInt, title: String, artist: String?) =
    Track(id, release, "$id-recording", 1u, position, title, 200_000u, artist, "$id-asset")
