//! Who is in the party and who leads it, read from chat as Odin's `PartyUtils`
//! does. Nothing here sends anything.

/// An account name, so that it can never carry more than one word into a command.
#[derive(Clone, Debug, PartialEq)]
pub struct Name(String);

impl Name {
    pub fn new(text: &str) -> Option<Self> {
        let ok = (1..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        ok.then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `Name` or `[RANK] Name`, and nothing else.
pub fn who(text: &str) -> Option<&str> {
    let mut name = text;
    if text.starts_with('[') {
        let (rank, rest) = text.split_once("] ")?;
        if rank[1..].contains(['[', ':', '>']) {
            return None;
        }
        name = rest;
    }
    Name::new(name).map(|_| name)
}

/// The name before `: ` in a chat line: a faction or status sign may follow it.
pub fn sender(text: &str) -> Option<&str> {
    who(text.strip_suffix(" ቾ").or_else(|| text.strip_suffix(" ⚒")).unwrap_or(text))
}

/// Someone who joined through the Party Finder.
#[derive(Debug, PartialEq)]
pub struct Join {
    pub name: Name,
    pub class: Option<String>,
    /// Class level in dungeons, Combat level in Kuudra.
    pub level: u32,
    /// Was not in the party before this line.
    pub new: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Change {
    /// Someone left, or the party is over.
    pub left: bool,
    pub join: Option<Join>,
}

#[derive(Default)]
pub struct Party {
    pub members: Vec<String>,
    /// Unknown when the party was formed before the mod saw it.
    pub leader: Option<String>,
    /// Classes of the members seen joining.
    classes: Vec<(String, String)>,
}

impl Party {
    pub fn leads(&self, own: &str) -> bool {
        !own.is_empty() && self.leader.as_deref() == Some(own)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The member meant by `text`: the whole name first, then the only name
    /// that starts with it.
    pub fn find(&self, text: &str) -> Option<&str> {
        let text = text.to_ascii_lowercase();
        if text.is_empty() {
            return None;
        }
        if let Some(name) = self.members.iter().find(|m| m.to_ascii_lowercase() == text) {
            return Some(name);
        }
        let mut starting = self.members.iter().filter(|m| m.to_ascii_lowercase().starts_with(&text));
        match (starting.next(), starting.next()) {
            (Some(name), None) => Some(name),
            _ => None,
        }
    }

    pub fn class_taken(&self, class: &str) -> bool {
        self.classes.iter().any(|c| c.1 == class && self.members.contains(&c.0))
    }

    pub fn set_class(&mut self, name: &str, class: &str) {
        self.classes.retain(|c| c.0 != name);
        self.classes.push((name.into(), class.into()));
    }

    fn add(&mut self, name: &str) {
        if !name.is_empty() && !self.members.iter().any(|m| m == name) {
            self.members.push(name.into());
        }
    }

    fn remove(&mut self, name: &str, change: &mut Change) {
        change.left = true;
        self.members.retain(|m| m != name);
        self.classes.retain(|c| c.0 != name);
        if self.leader.as_deref() == Some(name) {
            self.leader = None;
        }
    }

    /// A server chat message. `own` is the player's name.
    pub fn chat(&mut self, message: &str, own: &str) -> Change {
        let mut change = Change::default();
        // A player's own line is one line, whatever it says.
        if message.starts_with("Party > ") {
            let speaker = message["Party > ".len()..].split_once(": ").map(|s| s.0);
            let speaker = speaker.map(|s| s.strip_suffix(" ቾ").or_else(|| s.strip_suffix(" ⚒")).unwrap_or(s));
            if let Some(name) = speaker.and_then(who) {
                self.add(name);
            }
            return change;
        }
        for line in message.lines() {
            self.line(line, own, &mut change);
        }
        change
    }

    fn line(&mut self, line: &str, own: &str, change: &mut Change) {
        const OVER: [&str; 3] = [
            "The party was disbanded because all invites expired and the party was empty.",
            "The party was disbanded because the party leader disconnected.",
            "You left the party.",
        ];
        // Nobody left: playing alone must still requeue.
        if line == "You are not currently in a party." {
            self.clear();
            return;
        }
        let over = OVER.contains(&line)
            || line.strip_suffix(" has disbanded the party!").and_then(who).is_some()
            || line.strip_prefix("You have been kicked from the party by ").and_then(who).is_some();
        if over {
            change.left = true;
            self.clear();
            return;
        }
        if let Some(name) = line.strip_suffix(" joined the party.").and_then(who) {
            self.add(name);
            return;
        }
        let joined = line.strip_prefix("You have joined ");
        let joined = joined.and_then(|l| l.strip_suffix("'s party!").or_else(|| l.strip_suffix("' party!")));
        if let Some(name) = joined.and_then(who) {
            self.clear();
            self.add(name);
            self.add(own);
            self.leader = Some(name.into());
            return;
        }
        let gone = [
            (line, " has left the party."),
            (line, " has been removed from the party."),
            (line, " was removed from your party because they disconnected."),
            (line.strip_prefix("Kicked ").unwrap_or(""), " because they were offline."),
        ];
        if let Some(name) = gone.iter().find_map(|(line, end)| line.strip_suffix(end).and_then(who)) {
            self.remove(name, change);
            return;
        }
        if let Some(rest) = line.strip_prefix("The party was transferred to ") {
            if let Some((to, left)) = rest.split_once(" because ") {
                let left = left.strip_suffix(" left").and_then(who);
                if let (Some(to), Some(left)) = (who(to), left) {
                    self.add(to);
                    self.remove(left, change);
                    self.leader = Some(to.into());
                }
            } else if let Some((to, by)) = rest.split_once(" by ") {
                if let (Some(to), Some(by)) = (who(to), who(by)) {
                    self.add(to);
                    self.add(by);
                    self.leader = Some(to.into());
                }
            }
            return;
        }
        let away = line.strip_prefix("The party leader, ");
        let away = away.and_then(|l| {
            l.strip_suffix(" has disconnected, they have 5 minutes to rejoin before the party is disbanded.")
        });
        let back = line.strip_prefix("The party leader ").and_then(|l| l.strip_suffix(" has rejoined."));
        if let Some(name) = away.or(back).and_then(who) {
            self.add(name);
            self.leader = Some(name.into());
            return;
        }
        if let Some(rest) = line.strip_suffix(" to the party! They have 60 seconds to accept.") {
            if let Some((from, to)) = rest.split_once(" invited ") {
                if let (Some(from), Some(_)) = (who(from), who(to)) {
                    self.add(from);
                    self.leader.get_or_insert_with(|| from.into());
                }
            }
            return;
        }
        // A member may see this too, so it shows who leads only when nobody else
        // is known: the player listed a party while alone.
        if line == "Party Finder > Your party has been queued in the dungeon finder!" {
            self.add(own);
            if self.leader.is_none() && !own.is_empty() && self.members.iter().all(|m| m == own) {
                self.leader = Some(own.into());
            }
            return;
        }
        // "/p list" starts over, so that names long gone are dropped. Classes only
        // come from join lines, so they are kept for whoever is listed again.
        if line.strip_prefix("Party Members (").and_then(|l| l.strip_suffix(')')).is_some() {
            self.members.clear();
            self.leader = None;
            return;
        }
        let listed = ["Party Leader: ", "Party Moderators: ", "Party Members: "]
            .iter()
            .find_map(|start| Some((*start, line.strip_prefix(start)?)));
        if let Some((start, names)) = listed {
            for name in names.split('●').filter_map(|n| who(n.trim())) {
                self.add(name);
                if start == "Party Leader: " {
                    self.leader = Some(name.into());
                }
            }
            return;
        }
        if let Some(names) = line.strip_prefix("You'll be partying with: ") {
            names.split(", ").filter_map(|n| who(n.trim())).for_each(|n| self.add(n));
            return;
        }
        if let Some(rest) = line.strip_prefix("Party Finder > ") {
            self.finder(rest, change);
        }
    }

    fn finder(&mut self, rest: &str, change: &mut Change) {
        let parsed = if let Some((name, tail)) = rest.split_once(" joined the dungeon group! (") {
            let info = tail.strip_suffix(')').and_then(|i| i.rsplit_once(" Level "));
            info.and_then(|(class, level)| Some((name, Some(class.to_string()), level.parse().ok()?)))
        } else {
            rest.split_once(" joined the group! (Combat Level ")
                .and_then(|(name, tail)| Some((name, None, tail.strip_suffix(')')?.parse().ok()?)))
        };
        let Some((name, class, level)) = parsed else { return };
        let Some(name) = who(name).and_then(Name::new) else { return };
        let new = !self.members.iter().any(|m| m == name.as_str());
        // A class kept from before they left unseen is not theirs any more.
        if new {
            self.classes.retain(|c| c.0 != name.as_str());
        }
        self.add(name.as_str());
        change.join = Some(Join { name, class, level, new });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party(lines: &[&str]) -> Party {
        let mut p = Party::default();
        for line in lines {
            p.chat(line, "Me");
        }
        p
    }

    #[test]
    fn names_are_one_plain_word() {
        assert!(Name::new("a_B9").is_some());
        for bad in ["", "a b", "/p", "é", "Ａlex", "abcdefghijklmnopq", "a\nb"] {
            assert_eq!(Name::new(bad), None, "{bad}");
        }
        assert_eq!(who("[MVP+] Steve"), Some("Steve"));
        assert_eq!(who("Guild > Steve"), None);
        assert_eq!(who("[a: b] Steve"), None);
    }

    #[test]
    fn joins_add_and_set_the_leader() {
        let mut p = party(&["You have joined [MVP+] Boss' party!"]);
        assert_eq!(p.members, ["Boss", "Me"]);
        assert!(!p.leads("Me") && p.leader.as_deref() == Some("Boss"));
        p.chat("[VIP] Alex joined the party.", "Me");
        p.chat("Party > [MVP] Bob ⚒: hi", "Me");
        p.chat("You'll be partying with: [VIP] Cat, Dan", "Me");
        p.chat("Party Finder > Your party has been queued in the dungeon finder!", "Me");
        p.chat("Party Finder > Eve joined the dungeon group! (Mage Level 12)", "Me");
        p.chat("Party Finder > [MVP+] Fay joined the group! (Combat Level 30)", "Me");
        assert_eq!(p.members, ["Boss", "Me", "Alex", "Bob", "Cat", "Dan", "Eve", "Fay"]);
        let p = party(&["[MVP+] Me invited [VIP] Alex to the party! They have 60 seconds to accept."]);
        assert!(p.leads("Me"));
        assert_eq!(p.members, ["Me"]);
        // Listed while alone: the player leads.
        let queued = "Party Finder > Your party has been queued in the dungeon finder!";
        assert!(party(&[queued]).leads("Me"));
        // With someone else known and no leader, it stays unknown.
        assert_eq!(party(&["Al joined the party.", queued]).leader, None);
        assert_eq!(party(&["You have joined Boss's party!", queued]).leader.as_deref(), Some("Boss"));
    }

    #[test]
    fn the_member_list_keeps_known_classes() {
        let mut p = party(&["Party Finder > Al joined the dungeon group! (Mage Level 30)"]);
        p.set_class("Al", "Mage");
        for line in ["Party Members (2)", "Party Leader: Me ●", "Party Members: Al ●"] {
            p.chat(line, "Me");
        }
        assert!(p.class_taken("Mage"));
        // Not listed: not counted, nor against them when they come back.
        for line in ["Party Members (1)", "Party Leader: Me ●"] {
            p.chat(line, "Me");
        }
        assert!(!p.class_taken("Mage"));
        p.chat("Party Finder > Al joined the dungeon group! (Mage Level 30)", "Me");
        assert!(!p.class_taken("Mage"));
    }

    #[test]
    fn the_member_list_is_read_whole() {
        let p = party(&[
            "Old joined the party.",
            "Party Members (4)",
            "Party Leader: [MVP+] Me ●",
            "Party Moderators: [VIP] Mod ● ",
            "Party Members: [VIP] Alex ● Bob ● ",
        ]);
        assert_eq!(p.members, ["Me", "Mod", "Alex", "Bob"]);
        assert!(p.leads("Me"));
    }

    #[test]
    fn leaving_lines_remove_and_disbanding_clears() {
        for line in [
            "[VIP] Alex has left the party.",
            "Alex has been removed from the party.",
            "Kicked [MVP] Alex because they were offline.",
            "Alex was removed from your party because they disconnected.",
        ] {
            let mut p = party(&["Alex joined the party.", "Bob joined the party."]);
            assert!(p.chat(line, "Me").left, "{line}");
            assert_eq!(p.members, ["Bob"], "{line}");
        }
        for line in [
            "[MVP+] Boss has disbanded the party!",
            "You have been kicked from the party by Boss",
            "The party was disbanded because all invites expired and the party was empty.",
            "The party was disbanded because the party leader disconnected.",
            "You left the party.",
        ] {
            let mut p = party(&["You have joined Boss's party!"]);
            assert!(p.chat(line, "Me").left, "{line}");
            assert!(p.members.is_empty() && p.leader.is_none(), "{line}");
        }
        // Playing alone: the party is forgotten, but nobody left.
        let mut p = party(&["You have joined Boss's party!"]);
        assert!(!p.chat("You are not currently in a party.", "Me").left);
        assert!(p.members.is_empty() && p.leader.is_none());
    }

    #[test]
    fn leadership_moves() {
        let mut p = party(&["You have joined Boss's party!"]);
        p.chat("The party was transferred to [VIP] Me by Boss", "Me");
        assert!(p.leads("Me"));
        let change = p.chat("The party was transferred to Boss because [VIP] Me left", "Me");
        assert!(change.left && p.leader.as_deref() == Some("Boss"));
        p.chat("The party leader, [VIP] Al has disconnected, they have 5 minutes to rejoin before the party is disbanded.", "Me");
        assert_eq!(p.leader.as_deref(), Some("Al"));
        p.chat("The party leader Boss has rejoined.", "Me");
        assert_eq!(p.leader.as_deref(), Some("Boss"));
    }

    #[test]
    fn chat_cannot_pose_as_a_party_line() {
        let mut p = party(&["You have joined Boss's party!"]);
        for line in [
            "Party > Boss: The party was transferred to Eve by Boss",
            "Party > Boss: hi\nParty Leader: Eve",
            "[120] Eve: The party was transferred to Eve by Boss",
            "Guild > Eve: You have joined Eve's party!",
            "[MVP+] Eve: x joined the party.",
            "From Eve: You left the party.",
        ] {
            p.chat(line, "Me");
        }
        assert_eq!(p.members, ["Boss", "Me"]);
        assert_eq!(p.leader.as_deref(), Some("Boss"));
    }

    #[test]
    fn joins_tell_class_level_and_newness() {
        let mut p = Party::default();
        let join = p.chat("Party Finder > [VIP] Al joined the dungeon group! (Mage Level 30)", "Me").join.unwrap();
        assert_eq!((join.class.as_deref(), join.level, join.new), (Some("Mage"), 30, true));
        assert!(!p.chat("Party Finder > Al joined the dungeon group! (Tank Level 3)", "Me").join.unwrap().new);
        let join = p.chat("Party Finder > Bo joined the group! (Combat Level 24)", "Me").join.unwrap();
        assert_eq!((join.class, join.level), (None, 24));
        assert_eq!(p.chat("Party Finder > a b joined the group! (Combat Level 24)", "Me").join, None);
    }

    #[test]
    fn members_are_found_by_whole_name_then_one_prefix() {
        let p = party(&["Al joined the party.", "Alex joined the party.", "Bob joined the party."]);
        assert_eq!(p.find("al"), Some("Al"));
        assert_eq!(p.find("ALE"), Some("Alex"));
        assert_eq!(p.find("b"), Some("Bob"));
        for none in ["a", "", "x", "Alexx"] {
            assert_eq!(p.find(none), None, "{none}");
        }
    }
}
