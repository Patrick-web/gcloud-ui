# Tags and digests

Registry, level 1, lesson 2 · 4 minute read

## A long name

`europe-west2-docker.pkg.dev/northwind-prod-4481/shop/web:v12`

Read from the left: where, which project, which repository, which image, and then a **tag**.

> **Diagram 1.** Shows: the name split into its five parts. Highlighted: the tag.

## A tag is a sticker

A tag such as `v12` or `latest` is a label stuck on one image. Unless the repository forbids it, the label can be moved to another image later.

A **digest** is a fingerprint worked out from the image itself. It looks like `sha256:9f2c…`. It never points to anything else.

**Your turn.** You must run exactly the image that was tested. What do you use?

- The tag `latest`.
  - It moves every time somebody pushes.
- **The digest.** ✓
  - Yes.

**Your turn.** What does `latest` promise?

- That it is the newest and best image.
  - It is only a name. Somebody has to move it.
- **Nothing; it is an ordinary tag with a special name.** ✓
  - Right.

## Keep this one idea

Tags are for people. Digests are for being certain.

---

Sources, checked 2026-12-31:

- [Image names](https://cloud.google.com/artifact-registry/docs/docker/names)
