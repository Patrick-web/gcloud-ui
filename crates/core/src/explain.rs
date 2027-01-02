//! What the labels of the app mean, in one plain sentence each.

/// For a field or a section that the app names itself. Names that come from your data have none.
pub fn of(label: &str) -> Option<&'static str> {
    Some(match label {
        // Files and buckets.
        "Name" => "The full name of the file inside its bucket, folders included.",
        "Address" => "What to write when something else has to refer to this.",
        "Kind" => "What sort of thing this is.",
        "Size" => "How much room it takes. Point at the value for the exact number of bytes.",
        "Class" => "How it is stored. Colder classes cost less to keep and more to read.",
        "Created" => "When it first existed.",
        "Changed" => "When its content or its details were last written.",
        "Replaced" => "When a newer version took its place.",
        "Deleted" => "When it was deleted. It can still be brought back for a while.",
        "Can be restored until" => "After this moment Google removes it for good.",
        "Own date" => "A date that your own program gave this file.",
        "Protected" => "Why this file cannot be deleted or replaced for now.",
        "Public" => "Whether people who have not signed in can open it.",
        "Content type" => "What browsers are told the file is, which decides how they open it.",
        "Caching" => "How long browsers and caches may keep a copy before asking again.",
        "Disposition" => "Whether a browser shows the file or saves it, and under which name.",
        "Encoding" => "How the content is packed, for example compressed with gzip.",
        "Language" => "The language of the content, as browsers are told.",
        "Generation" => "A number that changes every time the content is written.",
        "Metageneration" => "A number that changes every time the details are changed.",
        "CRC32C" => "A short checksum, to see that a copy arrived unharmed.",
        "MD5" => "Another checksum of the content, used to compare two copies.",
        "ETag" => "A mark of this version, which programs use to see whether it changed.",
        "Encryption key" => "Your own key that the content is encrypted with.",
        "Encryption" => "Who holds the key that the content is encrypted with.",
        "Put together from" => "The file was made by joining this many uploaded parts.",
        "Location" => "Where in the world Google keeps the data.",
        "Default class" => "The class new files get when nobody chooses one.",
        "Autoclass" => "Whether Google moves each file to a colder or warmer class by how it is used.",
        "Folders" => "Whether folders are real things here, or only parts of file names.",
        "Versioning" => "Whether older versions of a file are kept when it is replaced or deleted.",
        "Soft delete" => "How long a deleted file can still be brought back.",
        "Retention" => "How long a file must be kept before anyone may delete it.",
        "Rules" => "What Google does with files by itself, for example deleting old ones.",
        "Public access" => "Whether the bucket may ever be opened to everybody.",
        "Access is given" => "Whether access is set for the whole bucket or also file by file.",
        "Requester pays" => "Whether whoever reads the files pays for the reading.",
        "Main page" => "The file shown when the bucket is opened as a website.",
        "Page when not found" => "The file shown when a website address leads nowhere.",
        "Other websites" => "Which other websites may read the files from a browser.",
        "Labels" => "Your own tags, used to find things and to split the bill.",
        "Buckets" => "How many buckets are chosen.",
        // Sections.
        "File" => "What the file is and when it was written.",
        "How browsers get it" => "What Google sends along when the file is read over the web.",
        "Own fields" => "Details that your own program or a person added to this file.",
        "For scripts" => "Numbers and marks that programs use to compare versions.",
        "Bucket" => "Where the bucket is and how it stores files.",
        "Files that are deleted" => "What can still be brought back after deleting or replacing.",
        "Lifecycle rules" => "What Google does with files by itself as they age.",
        "Who can reach it" => "What decides who may read and change the files.",
        "For websites" => "How the bucket behaves when a website reads from it.",
        "Where" => "The places where this was found.",
        "About the role" => "What the role is and what it allows.",
        "Account" => "Who this account is.",
        "The account" => "Who this account is and whether it can be used.",
        "Keys" => "Secrets that let a program sign in as this account.",
        "More roles" => "What this account has beyond the roles shown above.",
        "To check" => "Things worth a second look. Nothing here means nothing was noticed, not that all is safe.",
        "Who can act as it" => "People and accounts that can use this account's access.",
        "In the log" => "When it happened and what was called.",
        "The change" => "What was different afterwards.",
        "Who did it" => "The account that asked, and from where.",
        "This request" => "The other lines written while the same request was handled.",
        "Message" => "What the line says.",
        "The line" => "What every log line has: when it was written, how serious it is, and where it was filed.",
        "Where it came from" => "The service or machine that wrote the line.",
        "The request" => "The web request the line is about.",
        "The payload" => "What the program itself put into the line.",
        // Access.
        "As Google writes it" => "The same account as it stands in the access policy.",
        "Members" => "Who belongs to this group or domain.",
        "Role" => "A named set of permissions.",
        "Roles" => "The named sets of permissions that are given.",
        "Given on" => "Whether the role is given on the project, or on a folder or organisation above it.",
        "Condition" => "The role counts only while this is true.",
        "As it is written" => "The condition as it stands in the access policy.",
        "Made by" => "Who created it.",
        "What it is for" => "Google's own description of the role.",
        "Accounts" => "Who has this role.",
        "Other roles" => "Roles given higher up, which this app could not or did not list here.",
        "Others with it" => "Others who have the role on folders or the organisation above.",
        "State" => "Whether it can be used now.",
        "Unique number" => "The number Google knows the account by. It stays when the name is used again.",
        "Number" => "The number Google knows it by.",
        "Where it is from" => "Which project the account belongs to.",
        "On the project" => "The roles this account has on this project.",
        "On the project and above it" => "The roles this account has here and from folders and the organisation.",
        "From above" => "Access that comes from a folder or the organisation.",
        "Others" => "Everyone else who can do this.",
        "Newer roles on the account" => "Roles that also let someone use this account.",
        "Last used" => "When Google last saw it being used. Google looks back a limited time.",
        "Made" => "When the key was made.",
        "Ends" => "When the key or the access stops working.",
        "Google's own keys" => "Keys that Google makes and replaces itself. You cannot copy them.",
        "Google's warning" => "Google says this key is in the wrong hands.",
        "Command to take the role away" => "Copy it and run it yourself. This app only reads.",
        "Command to end this" => "Copy it and run it yourself. This app only reads.",
        "Command to switch the account off" => "Copy it and run it yourself. This app only reads.",
        "Command to switch the key off" => "Copy it and run it yourself. This app only reads.",
        "Service accounts with Owner or Editor" => "A program's account that can change nearly everything.",
        "Outside your domains" => "Accounts that are not from the domains you named under Settings.",
        "Can act as service accounts" => "Who can use the access of a program's account.",
        "Deleted accounts" => "Accounts that no longer exist but still stand in the policy.",
        // The audit log.
        "From address" => "The internet address the request came from.",
        "Key that was used" => "Which key of the account signed the request.",
        "Method" => "The operation that was asked for.",
        "On what" => "The thing that was asked about.",
        "Program" => "The program or browser that sent the request.",
        "Result" => "Whether it worked.",
        "Service" => "The part of Google Cloud that was asked.",
        "The whole entry" => "Everything Google recorded, as it is.",
        "What changed" => "The roles that were given or taken.",
        "What was tried" => "What was asked for and refused.",
        "When" => "The moment it happened.",
        "Who" => "The account that asked.",
        "Now" => "What is true at this moment.",
        "Project" => "The project this belongs to.",
        "Through" => "How the access is reached.",
        _ => return None,
    })
}

/// For a field of a log line, by the way a search writes it.
pub fn log(path: &str) -> &'static str {
    match path {
        "severity" => "How serious the program said this line is.",
        "timestamp" => "When it happened, by the clock of whatever wrote the line.",
        "receiveTimestamp" => "When Google received the line.",
        "logName" => "Which log the line was filed in.",
        "insertId" => "A mark that tells this line apart from others at the same moment.",
        "trace" => "The id shared by all lines of one request.",
        "spanId" => "Which step of the request wrote the line.",
        "traceSampled" => "Whether the request was also recorded in Cloud Trace.",
        "resource.type" => "What sort of thing wrote the line, such as a Cloud Run service.",
        "httpRequest.status" => "The answer code. 200 is fine, 400s are the caller's fault, 500s the server's.",
        "httpRequest.requestMethod" => "What the caller asked to do, such as GET to read or POST to send.",
        "httpRequest.requestUrl" => "The address that was asked for.",
        "httpRequest.latency" => "How long the answer took.",
        "httpRequest.userAgent" => "The browser or program that asked.",
        "httpRequest.remoteIp" => "The internet address the request came from.",
        _ => match path.split('.').next().unwrap_or_default() {
            "resource" => "A detail of the thing that wrote the line.",
            "httpRequest" => "A detail of the web request.",
            "labels" => "A tag put on the line by whatever wrote it.",
            "protoPayload" => "A field of the record that a Google service wrote.",
            _ => "A field your own program wrote into this log line.",
        },
    }
}

/// A small picture for a card. The number is the part that the card is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// Events on a line of time.
    Moments(&'static [&'static str], usize),
    /// Steps from the lowest to the highest.
    Steps(&'static [&'static str], usize),
    /// Things side by side.
    Parts(&'static [&'static str], usize),
}

/// The longer explanation of one tab or field.
#[derive(Debug, PartialEq, Eq)]
pub struct Card {
    /// The bar of tabs, or `field` for a field.
    pub bar: &'static str,
    /// The tab or the field, as it is named there.
    pub tab: &'static str,
    /// The id of the tool.
    pub tool: &'static str,
    pub name: &'static str,
    /// What it is.
    pub one: &'static str,
    /// When to use it.
    pub when: &'static str,
    /// Where to find it.
    pub at: &'static str,
    pub picture: Picture,
}

use Picture::{Moments, Parts, Steps};

macro_rules! cards {
    ($($bar:literal $tab:literal $tool:literal $name:literal: $one:literal $when:literal $at:literal $picture:expr;)*) => {
        &[$(Card { bar: $bar, tab: $tab, tool: $tool, name: $name, one: $one, when: $when, at: $at, picture: $picture }),*]
    };
}

impl Card {
    /// What a card is remembered by, such as `looks/Data`.
    pub fn key(&self) -> String {
        format!("{}/{}", self.bar, self.tab)
    }

    /// Whether these words are somewhere in it.
    pub fn says(&self, words: &str) -> bool {
        let all = format!("{} {} {} {}", self.name, self.one, self.when, self.at).to_lowercase();
        words.to_lowercase().split_whitespace().all(|w| all.contains(w))
    }
}

pub const CARDS: &[Card] = cards![
    "entry-tabs" "Fields" "logging" "Fields":
        "Everything one log line holds, as a list of names and values."
        "You want to read a value, or to search for more lines with the same one."
        "Logs, on an open line"
        Parts(&["Name", "Value", "Search for it"], 2);
    "entry-tabs" "JSON" "logging" "JSON":
        "The same line as Google writes it, with its nesting."
        "You need to paste it into a ticket, or to see which field sits inside which."
        "Logs, on an open line"
        Parts(&["{", "\"severity\": \"ERROR\"", "}"], 1);
    "entry-tabs" "This request" "logging" "This request":
        "Every log entry your program recorded while handling this one request."
        "You found an error and want to see what happened before it, inside the same request."
        "Logs, on a line that carries a request id"
        Moments(&["came in", "read", "asked", "gave up"], 3);
    "entry-tabs" "Same time" "logging" "Same time":
        "What was logged just before and after this entry, even while handling other requests."
        "This request's own entries don't show the cause. Something else, such as the database, may have been slow."
        "Logs, on an open line"
        Moments(&["payments", "database", "this line", "checkout"], 2);
    "looks" "Data" "spanner" "Data":
        "The rows of the table, read a page at a time."
        "You want to see what is stored."
        "Spanner, on an open table"
        Parts(&["Filter", "Rows", "Row"], 1);
    "looks" "Schema" "spanner" "Schema":
        "The columns, keys and indexes of the table."
        "You are about to write a query and need the names and types."
        "Spanner, on an open table"
        Parts(&["Columns", "Keys", "Indexes"], 0);
    "looks" "DDL" "spanner" "DDL":
        "The statements that would make this table again."
        "You want the exact definition, or to copy it elsewhere."
        "Spanner, on an open table"
        Parts(&["CREATE TABLE", "CREATE INDEX"], 0);
    "parts" "Databases" "spanner" "Databases":
        "The databases in this instance."
        "You want to open one, or to see which there are."
        "Spanner, on an open instance"
        Parts(&["Instance", "Database", "Table"], 1);
    "parts" "DDL" "spanner" "DDL":
        "The statements that would make the whole database again."
        "You want the exact definition of everything in it."
        "Spanner, on an open database"
        Parts(&["CREATE TABLE", "CREATE INDEX", "CREATE VIEW"], 0);
    "parts" "Schema" "spanner" "Schema":
        "The tables drawn as boxes, with lines between those that belong together."
        "You are new to the database and want to see how it is put together."
        "Spanner, on an open database"
        Parts(&["Customers", "Orders", "Lines"], 1);
    "parts" "Protobuf types" "spanner" "Protobuf types":
        "The message types that columns of this database can hold."
        "A column holds bytes of a message and you want to know its fields."
        "Spanner, on an open database"
        Parts(&["Bytes", "Type", "Fields"], 1);
    "parts" "Backups" "spanner" "Backups":
        "Copies of a database as it was at one moment, kept by Google."
        "You want to know whether lost data can be brought back, and from when."
        "Spanner, on an open instance or database"
        Moments(&["backup", "backup", "now"], 2);
    "parts" "Operations" "spanner" "Operations":
        "Long jobs that Google ran or is running here, such as changing a schema."
        "A change seems stuck, or you want to know when one finished."
        "Spanner, on an open instance or database"
        Steps(&["asked", "running", "done"], 1);
    "bucket-pages" "Files" "storage" "Files":
        "The files of the bucket, in folders made from their names."
        "You want to find, open, download or add a file."
        "Cloud Storage, in a bucket"
        Parts(&["Bucket", "Folder", "File"], 2);
    "bucket-pages" "Settings" "storage" "Settings":
        "How the whole bucket stores files and what it does with old ones."
        "You want to know why files disappear, or whether deleted ones can come back."
        "Cloud Storage, in a bucket"
        Parts(&["Place", "Class", "Rules"], 2);
    "bucket-pages" "Access" "storage" "Access":
        "Who may read and change the files of this bucket."
        "You want to check that nothing is public, or why somebody is refused."
        "Cloud Storage, in a bucket"
        Parts(&["Who", "Role", "Bucket"], 1);
    "details-pages" "Preview" "storage" "Preview":
        "What is inside the file, without saving it first."
        "You want to check that it is the file you mean."
        "Cloud Storage, on a selected file"
        Parts(&["File", "What it shows"], 1);
    "details-pages" "Details" "storage" "Details":
        "What Google records about the file: size, type, dates and fields."
        "A browser handles the file wrongly, or you need its address."
        "Cloud Storage, on a selected file"
        Parts(&["Size", "Type", "Changed"], 1);
    "details-pages" "Versions" "storage" "Versions":
        "Older copies of the same file that the bucket still keeps."
        "A file was replaced or deleted and you want the earlier one."
        "Cloud Storage, on a selected file"
        Moments(&["first", "replaced", "now"], 1);
    "iam-pages" "Access" "iam" "Access":
        "Every account with a role on this project, and which roles."
        "You want to know who can do something here."
        "IAM"
        Parts(&["Who", "Role", "Project"], 0);
    "iam-pages" "Service accounts" "iam" "Service accounts":
        "Accounts that programs use instead of a person."
        "You want to know what a program may do, or whether it has keys."
        "IAM"
        Parts(&["Program", "Account", "Roles"], 1);
    "iam-pages" "Changes" "iam" "Changes":
        "Who gave or took away access, and when, from the audit log."
        "Somebody can do something they could not before, or the other way round."
        "IAM"
        Moments(&["given", "taken", "given"], 1);
    "account-parts" "Roles" "iam" "Roles":
        "The named sets of permissions that this account holds."
        "You want to know what it can do."
        "IAM, on an open account"
        Parts(&["Account", "Role", "Permissions"], 1);
    "account-parts" "Keys" "iam" "Keys":
        "Secrets that let a program sign in as this account."
        "You want to find old keys, or one that may have leaked."
        "IAM, on an open service account"
        Parts(&["Key", "Signs in as", "Account"], 0);
    "account-parts" "Changes" "iam" "Changes":
        "What happened to this account and what it did to access."
        "You are looking into one account after something went wrong."
        "IAM, on an open account"
        Moments(&["made", "given", "key"], 2);
    "role-parts" "About" "iam" "About a role":
        "What the role is for and who has it here."
        "You met a role name and want to know what it means."
        "IAM, on an open role"
        Parts(&["Role", "Purpose", "Who"], 1);
    "role-parts" "Permissions" "iam" "Permissions":
        "The single actions that the role allows."
        "You need to know exactly whether a role lets somebody do one thing."
        "IAM, on an open role"
        Parts(&["Role", "Permission", "Action"], 1);
    "field" "Severity" "logging" "Severity":
        "How serious the program said a line is, from Debug to Emergency."
        "Start with \u{201c}Errors and worse\u{201d} to see only what failed."
        "Logs, on an open line"
        Steps(&["Debug", "Info", "Warning", "Error", "Critical"], 3);
    "field" "Principal email" "logging" "Principal":
        "Who did something: a person, or a program with its own account."
        "You want to know who changed a setting or read a secret."
        "Logs, on an audit line"
        Parts(&["Person", "Program", "Google"], 1);
    "field" "Who" "iam" "Principal":
        "Who did something: a person, or a program with its own account."
        "You want to know who changed a setting or read a secret."
        "IAM, on an open change"
        Parts(&["Person", "Program", "Google"], 1);
];

/// The card of a tab or field. A tab can say more after its name, such as how many it holds.
pub fn card(bar: &str, name: &str) -> Option<&'static Card> {
    let named = |c: &Card| {
        name.strip_prefix(c.tab)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(','))
    };
    CARDS.iter().find(|c| c.bar == bar && named(c))
}

/// What a fact about a BigQuery table or query job means.
pub fn bigquery(label: &str) -> Option<&'static str> {
    Some(match label {
        "Type" => "A table holds rows. A view is a saved query that reads from tables each time.",
        "Rows" => "How many rows it holds. Rows that arrived in the last minutes may not be counted yet.",
        "Size" => "How much data it holds. A query that reads every column reads about this much.",
        "Location" => "Where the data is kept. A query can only join data from one location.",
        "Partitioning" => "How the table is cut into parts. Filtering on this column makes a query read less.",
        "Clustering" => "The columns the rows are sorted by. Filtering on them can make a query read less.",
        "Expires" => "When the table is removed by itself.",
        "Created" => "When it first existed.",
        "Changed" => "When its data or its settings last changed.",
        "Description" => "What the people who made it wrote about it.",
        "State" => "Where the job is: waiting, running, finished well, failed or cancelled.",
        "Started" => "When the job began.",
        "User" => "Who ran the query.",
        "Billed" => "How much data you pay for. At least 10 MB for each table that was read.",
        "Duration" => "How long it took from start to end.",
        "Cache" => "The result of the same query was still kept, so nothing was read or billed again.",
        "Job ID" => "The name Google gave this run. Use it to find the run in logs or the console.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_found_by_its_bar_and_name_also_with_a_count() {
        let found = card("entry-tabs", "This request, 6 lines").unwrap();
        assert_eq!(found.name, "This request");
        assert_eq!(
            card("parts", "DDL").unwrap().one,
            "The statements that would make the whole database again."
        );
        assert_eq!(card("entry-tabs", "This requests"), None);
    }

    #[test]
    fn a_field_of_your_program_says_so_and_a_known_one_says_more() {
        assert_eq!(
            log("jsonPayload.order"),
            "A field your own program wrote into this log line."
        );
        assert!(log("severity").starts_with("How serious"));
        assert_eq!(of("photographer"), None);
    }
}
