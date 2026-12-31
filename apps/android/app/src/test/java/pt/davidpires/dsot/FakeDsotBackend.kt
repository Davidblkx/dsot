package pt.davidpires.dsot

import java.io.File
import java.util.concurrent.CountDownLatch
import pt.davidpires.dsot.data.DsotBackend
import pt.davidpires.dsot.ffi.Artist
import pt.davidpires.dsot.ffi.ArtistDetails
import pt.davidpires.dsot.ffi.ArtistSummary
import pt.davidpires.dsot.ffi.CacheStats
import pt.davidpires.dsot.ffi.CatalogArtist
import pt.davidpires.dsot.ffi.CatalogArtistDetails
import pt.davidpires.dsot.ffi.CatalogArtistSearchReport
import pt.davidpires.dsot.ffi.CatalogHit
import pt.davidpires.dsot.ffi.CatalogProvider
import pt.davidpires.dsot.ffi.CatalogSearchReport
import pt.davidpires.dsot.ffi.DanglingFile
import pt.davidpires.dsot.ffi.DanglingFilesReport
import pt.davidpires.dsot.ffi.DeleteDanglingReport
import pt.davidpires.dsot.ffi.DeviceInfo
import pt.davidpires.dsot.ffi.DuplicateArtistGroup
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
import pt.davidpires.dsot.ffi.LocalDataSummary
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
import pt.davidpires.dsot.ffi.ScanReport
import pt.davidpires.dsot.ffi.SearchResults
import pt.davidpires.dsot.ffi.StorageStatus
import pt.davidpires.dsot.ffi.SyncOutcome
import pt.davidpires.dsot.ffi.SyncStats
import pt.davidpires.dsot.ffi.TaskInfo
import pt.davidpires.dsot.ffi.TaskKind
import pt.davidpires.dsot.ffi.TaskStatus
import pt.davidpires.dsot.ffi.Track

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
            MergeArtistsReport(target, sourceIds.size.toUInt(), 1u, 0u, 0u, 0u)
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
        ArtistDetails(artist, listOf("Alias of ${artist.name}"), groups.filter { it.artistId == id })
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
        val release = releases.find { it.id == id }.found()
        val group = groups.first { it.id == release.releaseGroupId }
        val artist = artists.find { it.id == group.artistId }
        ReleaseDetails(release, artist, tracks.filter { it.releaseId == id })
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
