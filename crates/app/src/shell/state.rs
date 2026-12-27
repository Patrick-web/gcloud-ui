//! What the shell knows, without any drawing.

use cloud_core::projects::{Listed, Project, arrange, is_valid_id};
use cloud_core::settings::Settings;
use cloud_core::{CloudError, ErrorKind, Remote, Ticket, Tickets};
use cloud_gcp::Account;

#[derive(Default)]
pub struct ShellState {
    pub account: Remote<Account>,
    pub projects: Remote<Vec<Project>>,
    pub project: Option<String>,
    pub tool: usize,
    pub signing_in: bool,
    /// The address of the last one who was signed in. The list of projects is theirs.
    whose: Option<String>,
    logins: Tickets,
    lists: Tickets,
}

/// What the work area shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    /// The first login check is running and there is nothing to show yet.
    Checking,
    /// Something has to be set up before anything works.
    Setup(CloudError),
    /// Signed in, but no project is open.
    ChooseProject,
    Tool,
}

impl ShellState {
    pub fn new(settings: &Settings, tools: &[&str]) -> Self {
        Self {
            project: settings.last_project.clone(),
            tool: settings
                .last_tool
                .as_deref()
                .and_then(|id| tools.iter().position(|t| *t == id))
                .unwrap_or(0),
            ..Self::default()
        }
    }

    /// `opened` says whether a tool already shows data. Then a lost login must not take the screen away.
    pub fn screen(&self, opened: bool) -> Screen {
        match &self.account {
            // Waiting for the browser can take minutes; the setup page explains it.
            _ if self.signing_in && !opened => Screen::Setup(CloudError::new(ErrorKind::SignedOut, "")),
            Remote::Failed(e, None) if e.is_login() && !opened => Screen::Setup(e.clone()),
            Remote::Idle | Remote::Loading if !opened => Screen::Checking,
            _ if self.project.is_none() => Screen::ChooseProject,
            _ => Screen::Tool,
        }
    }

    /// Counts the login checks, so that each starts with fresh patience.
    pub fn attempt(&self) -> u64 {
        self.logins.issued()
    }

    pub fn begin_login(&mut self) -> Ticket {
        self.account.begin();
        self.logins.issue()
    }

    pub fn finish_login(&mut self, ticket: Ticket, result: Result<Account, CloudError>) -> bool {
        let current = self.logins.is_current(ticket);
        if current {
            self.signing_in = false;
            // An old account must not be shown for a login that no longer works.
            if result.as_ref().is_err_and(CloudError::is_login) {
                self.account = Remote::Idle;
            }
            if let Ok(account) = &result
                && self.whose.as_ref() != Some(&account.email)
            {
                self.whose = Some(account.email.clone());
                self.projects = Remote::Idle;
                self.lists.revoke();
            }
            self.account.finish(result);
        }
        current
    }

    pub fn cancel_sign_in(&mut self) {
        self.logins.revoke();
        self.signing_in = false;
        self.account.cancel();
        if self.account.is_idle() {
            self.account = Remote::Failed(CloudError::new(ErrorKind::SignedOut, ""), None);
        }
    }

    pub fn begin_projects(&mut self) -> Ticket {
        self.projects.begin();
        self.lists.issue()
    }

    pub fn finish_projects(&mut self, ticket: Ticket, result: Result<Vec<Project>, CloudError>) -> bool {
        let current = self.lists.is_current(ticket);
        if current {
            self.projects.finish(result);
        }
        current
    }

    pub fn project_name<'a>(&'a self, settings: &'a Settings) -> Option<&'a str> {
        let id = self.project.as_deref()?;
        let listed = self.projects.value().and_then(|all| all.iter().find(|p| p.id == id));
        Some(listed.map(|p| p.name.as_str()).or(settings.name_of(id)).unwrap_or(id))
    }

    /// The switcher's rows, and the typed text when it could be the id of a project that is not listed.
    pub fn switcher(&self, settings: &Settings, favourites: &[String], query: &str) -> (Vec<Listed>, Option<String>) {
        let mut all = self.projects.value().cloned().unwrap_or_default();
        for id in settings.recents.iter().chain(favourites) {
            if let (Some(name), false) = (settings.name_of(id), all.iter().any(|p| &p.id == id)) {
                all.push(Project {
                    id: id.clone(),
                    name: name.into(),
                    ..Project::default()
                });
            }
        }
        let mut rows = arrange(&all, favourites, &settings.recents, query);
        // The project that is open already is the least likely wish.
        let current = |r: &Listed| Some(&r.project.id) == self.project.as_ref();
        rows.sort_by_key(|r| (r.section as u8, current(r)));
        let typed = query.trim();
        // A single word that fits projects is a search. With a hyphen it can still be the id of another one.
        let could_be_id = rows.is_empty() || typed.contains('-');
        let direct = is_valid_id(typed) && could_be_id && !rows.iter().any(|r| r.project.id == typed);
        (rows, direct.then(|| typed.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        Account {
            email: "ada@example.com".into(),
        }
    }

    #[test]
    fn the_first_check_leads_to_setup_or_to_a_project() {
        let mut s = ShellState::new(&Settings::default(), &["spanner"]);
        let t = s.begin_login();
        assert_eq!(s.screen(false), Screen::Checking);
        let missing = CloudError::new(ErrorKind::GcloudMissing, "");
        s.finish_login(t, Err(missing.clone()));
        assert_eq!(s.screen(false), Screen::Setup(missing));
        let t = s.begin_login();
        s.finish_login(t, Ok(account()));
        assert_eq!(s.screen(false), Screen::ChooseProject);
        s.project = Some("p".into());
        assert_eq!(s.screen(false), Screen::Tool);
    }

    #[test]
    fn a_login_lost_while_working_keeps_the_tool() {
        let mut s = ShellState {
            project: Some("p".into()),
            ..Default::default()
        };
        let t = s.begin_login();
        s.finish_login(t, Ok(account()));
        let t = s.begin_login();
        s.finish_login(t, Err(CloudError::new(ErrorKind::SessionExpired, "")));
        assert_eq!(s.screen(true), Screen::Tool);
    }

    #[test]
    fn an_older_login_answer_is_ignored() {
        let mut s = ShellState::default();
        let old = s.begin_login();
        let new = s.begin_login();
        assert!(s.finish_login(new, Ok(account())));
        assert!(!s.finish_login(old, Err(CloudError::new(ErrorKind::SignedOut, ""))));
        assert!(s.account.value().is_some());
    }

    #[test]
    fn cancelling_a_sign_in_returns_to_the_setup_page() {
        let mut s = ShellState::default();
        let t = s.begin_login();
        s.signing_in = true;
        s.cancel_sign_in();
        assert!(matches!(s.screen(false), Screen::Setup(_)));
        assert!(
            !s.finish_login(t, Ok(account())),
            "the cancelled sign-in must not come back"
        );
    }

    #[test]
    fn somebody_else_does_not_get_the_projects_of_the_one_before() {
        let mut s = ShellState::default();
        let login = |s: &mut ShellState, email: &str| {
            let t = s.begin_login();
            let account = Account { email: email.into() };
            assert!(s.finish_login(t, Ok(account)));
        };
        let shop = || Project {
            id: "shop".into(),
            ..Project::default()
        };
        login(&mut s, "ada@example.com");
        let t = s.begin_projects();
        assert!(s.finish_projects(t, Ok(vec![shop()])));
        // The login ran out, and the same one came back.
        let expired = s.begin_login();
        s.finish_login(expired, Err(CloudError::new(ErrorKind::SessionExpired, "")));
        login(&mut s, "ada@example.com");
        assert!(s.projects.value().is_some());
        let late = s.begin_projects();
        login(&mut s, "bo@example.com");
        assert!(s.projects.value().is_none());
        assert!(
            !s.finish_projects(late, Ok(vec![shop()])),
            "an answer for the one before"
        );
        // A list that can't be read brings nothing back.
        let t = s.begin_projects();
        s.finish_projects(t, Err(CloudError::new(ErrorKind::Offline, "")));
        assert!(s.projects.value().is_none());
    }

    #[test]
    fn a_failed_list_still_accepts_a_typed_id() {
        let mut s = ShellState::default();
        let t = s.begin_projects();
        s.finish_projects(t, Err(CloudError::new(ErrorKind::Offline, "")));
        let (rows, direct) = s.switcher(&Settings::default(), &[], "my-own-project");
        assert!(rows.is_empty());
        assert_eq!(direct.as_deref(), Some("my-own-project"));
        assert_eq!(s.switcher(&Settings::default(), &[], "my own").1, None);
    }

    #[test]
    fn the_last_tool_and_project_open_again() {
        let mut settings = Settings::default();
        settings.visit("p-123456");
        settings.last_tool = Some("storage".into());
        let s = ShellState::new(&settings, &["spanner", "storage"]);
        assert_eq!((s.project.as_deref(), s.tool), (Some("p-123456"), 1));
        settings.last_tool = Some("removed".into());
        assert_eq!(ShellState::new(&settings, &["spanner"]).tool, 0);
    }
}
