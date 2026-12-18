# DevCleaner releases

For each feature update, bump the Cargo package version, integrate the changes into main and wait for the Windows and Linux builds and tests on main to pass. Publish a GitHub Release by updating release.json with the matching version tag, source commit, successful main build run ID and Russian release notes. Verify both downloadable archives and their SHA-256 checksums in the publish job before reporting completion. Keep existing releases intact.
