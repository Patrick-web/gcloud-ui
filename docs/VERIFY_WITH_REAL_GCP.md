# To verify with a real Google Cloud login

This app was built without a login, against a stand-in server. These checks only read. Each takes about a minute.

## Foundation

1. **Sign-in is picked up.** Run `gcloud auth list` in a terminal, then start the app. The status bar shows the same account.
2. **Projects are listed.** Press Cmd+P. The list matches `gcloud projects list`.
3. **A missing permission is named.** Open a project where you have no Spanner access. The message names the permission and the project.
4. **An API that is off is named.** Open a project without Spanner. The message offers "Enable in the console". Do not press it unless you want that.
