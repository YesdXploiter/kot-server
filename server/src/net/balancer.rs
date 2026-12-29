//! Balancer: the first address the game asks. The game also downloads news and festival pictures from here.

use std::net::TcpListener;
use std::sync::Arc;

use super::http::{self, Reply};
use crate::game::feast;
use crate::server::Server;

/// Clients with the game's own code ask at this address: the patcher writes it into them.
const STOCK: &str = "/stock";

/// The game will connect to the same place it came to itself: over the cable that is its 127.0.0.1, over Wi-Fi the computer's network address.
/// The game shows the maintenance window with a countdown only from this reply, `left` is milliseconds.
pub fn serve(listener: TcpListener, game: u16, stock: u16, server: Arc<Server>) {
    http::serve(listener, move |request| {
        if request.path.starts_with("/news/") {
            return http::picture(server.store.picture(&server.look(), &request.path));
        }
        if let Some(name) = request.path.strip_prefix("/feast/").filter(|name| feast::is_picture(name)) {
            return http::picture([&server.own.join("game"), &server.content].iter().find_map(|folder| std::fs::read(folder.join("feast").join(name)).ok()));
        }
        let game_port = if request.path.starts_with(STOCK) { stock } else { game };
        let closed = server.world().closed_for();
        let maintenance = closed.map_or("maintenance=\"false\"".to_owned(), |left| format!("maintenance=\"true\" left=\"{:.0}\"", left * 1000.0));
        let body = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<server host=\"{}\" port=\"{game_port}\" {maintenance} update_client=\"false\"/>\n",
                           request.address.ip());
        Reply::Page { code: 200, kind: "text/xml", body: body.into_bytes() }
    });
}
