..
   auragram - Telegram MTProto API Client Library for Rust
   Copyright (C) 2026-present irisXDR <https://github.com/irisXDR>

   This file is part of auragram.

   auragram is free software: you can redistribute it and/or modify
   it under the terms of the GNU Affero General Public License v3.0 as published
   by the Free Software Foundation, either version 3 of the License, or
   (at your option) any later version.

   auragram is distributed in the hope that it will be useful,
   but WITHOUT ANY WARRANTY; without even the implied warranty of
   MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
   GNU Affero General Public License v3.0 for more details.

   auragram is inspired from Pyroblack <https://github.com/eymarv/pyroblack>

   You should have received a copy of the GNU Affero General Public License v3.0
   along with auragram.  If not, see <http://www.gnu.org/licenses/>.

Media transfers
===============

To upload and **send** a file to a chat, start with :doc:`../api/send-document`. For other media types, see :doc:`../api/sending`.

Use ``auragram::transfers`` for upload, download, and range streams. ``TransferOptions`` controls worker count, part and chunk sizes, and timeout. A ``MemoryGate`` can bound in-flight download chunks across streams. Start with the defaults and tune against your process's actual memory use and Telegram limits.

Download chunks default to 1 MiB. To use smaller chunks, set ``chunk_size``
to a nonzero multiple of 4 KiB that evenly divides 1 MiB. Disk and stream
workers use that size for the request and check the exact short tail at EOF.
Smaller chunks download directly from the file's data center without CDN
redirects; the default 1 MiB setting keeps CDN support.

Full and ranged streams return an error if workers stop before producing all
the requested bytes. Handle errors from the stream even after it has produced
a valid prefix; an early end is not a successful download.

Each stream bounds the combined fetch and reorder backlog by its worker count,
with up to two additional chunks queued for the consumer (one for a single
worker). ``MemoryGate`` can also limit the fetch and reorder backlog across
streams.

Use ``upload_file`` for a local path or ``upload_bytes`` for an in-memory buffer. Both return an ``UploadedFile`` without posting a message. You can then pass the handle to ``send_uploaded_document_to_with_caption`` or another ``send_uploaded_*`` helper. In-memory uploads share the source buffer across workers rather than making a full copy per worker.

Bot uploads pace file-part requests at up to 20 MiB/s of payload per client,
shared across concurrent uploads and connections. This avoids bursts that can
trigger Telegram flood waits. If Telegram requests a wait, that client's
upload workers pause before sending more parts. User-account uploads are not
subject to this pacing.

Use ``upload_file_with_progress`` or ``upload_bytes_with_progress`` to receive
``UploadProgress`` snapshots. They count bytes acknowledged by Telegram, not
bytes read or queued for sending. Callbacks run serially and may skip
intermediate values. Only a successful upload reports the full size. Keep
callbacks brief; cancel by dropping the upload future.

Use ``download_file_with_progress`` with a ``DownloadSource`` (including a
``DocumentRefresh`` when needed), or ``download_sent_document_with_progress``.
Snapshots count validated bytes accepted by the output writers. Completion
is reported only after the workers flush their writes; this is not an fsync.
A failed or cancelled download may leave a partial output file.

File references are scoped to the account that resolved them. Resolve locations separately for each account in a multi-source download. For channel media, supply ``DocumentRefresh`` on supported paths so an expired file reference can be refreshed without switching media.
