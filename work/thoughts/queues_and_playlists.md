# context

this file contains my vision for the way playlists and queues will work on dsot

## playlists

playlists are a list of recordings in a specific order. users can duplicate, delete, reorder, increment, etc. playlists are not live updates, meaning that a user can edit on one machine and at the same time in other and when syncing  duplicated tracks can appear or other changes. this is ok because dsot playlist are not meant for multiple users, only queues are. Also, when a user starts playing a playlist, it creates a new queue (more details bellow) with those recordings, and updating a playlist after starting a queue, does not change the queue.

## Queues

traditionally a queue is not more than a special playlist, and with newer players and their smart DJ they become infinite playlists. I have multiple problems with the way they work in most players I use. the problems I usually hit is, no memory, either I turn off the PC, press something by mistake or the software has some crash and puff everything is lost. and another pain is that I create a playlist, start playing it, but want to continue adding tracks to both queue and playlist. for both problems I have some ideas.

for dsot I want to turn queues into a first party system and at their core they are a collection of recordings in a specific order (so also a special kind of playlist). when a user starts playing a song it creates a new queue with date, device id and a live toggle to on and a active_record_id field for the recording id. if another queue was playing its live toggle changes to false. users can then add more tracks to the live queue, reorder and remove entries. when the player finish a track it checks the track that is playing, looks for it the queue and picks the next one. if loop is enabled, and it's the last one, jumps to the beginning. there's no auto dj. shuffle is a action on the queue itself not a player mode so contrary to most players, pressing it is not on/off, but a destructive action.

the active playlist is a value scoped at the current dsot instance.

because every queue is saved, we will have a queue screen where we list all previous queues and we can even see ones from other devices and this allows use to press resume and turn that queue into the active one and continues playing the last active recording.

to avoid this growing to infinity by default we will delete queues when a new queue is created, based on:
- total length, less than 30m of playtime
- number of tracks, 4 or less tracks
- total number of saved queues, if a new queue is created and we have more than 50, deleted the oldest one

all this values can be configured in settings.

another thing that I want is a quick sync for queues, not sure how to work this into our sync strategy, but if I'm playing music on my pc, when I open dsot in my phone I should be able to quickly resume the queue here. this also come to play if multiple changes happen, would be nice if I have a raspberry pi playing a queue, and I could add some tracks to it in my phone and automatically raspberry pi would update. I think this could be a mechanism that when an instance is playing music has some listener for changes to that queue on the Network but if ignores other changes (can this be done on iron or we need a proper event system?)

regarding the second pain point, update a playlist after the queue has started, I still don't want to mix the two or have real time sync. like I said in playlist section, they are static lists and not meant to be edited in multiple devices. so having the queue automatically sync with a playlist would create confusion. instead I wand a simple action "sync to playlist" where I click, select the playlist and the queue is recreated keeping the active recording playing.