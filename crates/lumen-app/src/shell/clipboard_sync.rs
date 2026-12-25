//! Clipboard sync with the Host clipboard.

use super::{LumenApp, Screen, UserEvent};
use crate::clipboard::{self, HostRequest};

/// What the Host said to a [`HostRequest`].
pub(super) enum ClipboardReply {
    Fetched(Result<String, lumen_proto::http::HostError>),
    Sent(String, Result<(), lumen_proto::http::HostError>),
}

pub(super) type ClipboardQueue = tokio::sync::mpsc::UnboundedSender<HostRequest>;

impl LumenApp {
    /// Clipboard sync: send the local clipboard's text to the Host when it has something new.
    pub(super) fn send_local_clipboard(&mut self) {
        let (Screen::Stream(s), Some(w)) = (&mut self.screen, &mut self.win) else {
            return;
        };
        let request = s
            .clipboard
            .focus_gained(&mut clipboard::system_clipboard(&mut w.egui));
        if let Some(request) = request {
            self.host_clipboard(request);
        }
    }

    /// Clipboard sync: `packets` went to the Host; a copy or cut key combo among them fetches the Host's text
    /// soon, while the window still has focus ([`clipboard::ClipboardSync::key_sent`]).
    pub(super) fn keys_sent(&mut self, packets: &[lumen_proto::input::InputPacket]) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let now = std::time::Instant::now();
        let requests: Vec<HostRequest> = packets
            .iter()
            .filter_map(|p| s.clipboard.key_sent(p, now))
            .collect();
        for request in requests {
            self.host_clipboard(request);
        }
    }

    /// Clipboard sync: makes `request` of the Host clipboard; the reply comes back as a
    /// [`UserEvent::Clipboard`].
    pub(super) fn host_clipboard(&self, request: HostRequest) {
        if let Screen::Stream(s) = &self.screen {
            let _ = s.clipboard_queue.send(request);
        }
    }

    /// Clipboard sync: the task that makes a Stream's Host clipboard requests one at a time, in order, so a
    /// fetch never returns the Host's old text after a send that was asked for first. It ends with the Stream
    /// (when the sender is dropped).
    pub(super) fn clipboard_worker(&self, client: lumen_proto::HostClient) -> ClipboardQueue {
        let (queue, mut requests) = tokio::sync::mpsc::unbounded_channel::<HostRequest>();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            while let Some(request) = requests.recv().await {
                let reply = match request {
                    HostRequest::Fetch => ClipboardReply::Fetched(client.clipboard_text().await),
                    // Requests asked meanwhile wait behind it, so they stay in order.
                    HostRequest::FetchAfter(delay) => {
                        tokio::time::sleep(delay).await;
                        ClipboardReply::Fetched(client.clipboard_text().await)
                    }
                    HostRequest::Send(text) => {
                        let result = client.set_clipboard_text(&text).await;
                        ClipboardReply::Sent(text, result)
                    }
                };
                let _ = proxy.send_event(UserEvent::Clipboard(reply));
            }
        });
        queue
    }

    pub(super) fn on_clipboard_reply(&mut self, reply: ClipboardReply) {
        let (Screen::Stream(s), Some(w)) = (&mut self.screen, &mut self.win) else {
            return;
        };
        match reply {
            ClipboardReply::Sent(text, result) => s.clipboard.sent(text, result),
            ClipboardReply::Fetched(result) => s
                .clipboard
                .fetched(result, &mut clipboard::system_clipboard(&mut w.egui)),
        }
    }
}
