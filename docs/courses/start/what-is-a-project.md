# What is a project?

Google Cloud from zero, lesson 2 · 3 minute read

## Everything lives in one

Before Northwind can make anything in Google Cloud, it needs a **project**.

A project is a container for one piece of work. The shop’s files, its database and its records all sit inside the shop’s project. So does the list of who may touch them.

> **Diagram 1.** Shows: a box named “Shop” holding a bucket, a database and a list of people. Highlighted: the box.

## More than one

Northwind keeps two projects for its shop: one for trying things, and one that real customers use. The second is called **production**.

Keeping them apart means a mistake while trying something cannot touch a real order.

**Your turn.** A new developer wants to practise deleting files. Where should they do it?

- In the production project, carefully.
  - Careful people still make mistakes. There the files are real.
- **In the project for trying things.** ✓
  - Yes. Whatever goes wrong stays in that project.

## A project has two names

It has a **name**, which people read and which you can change. It also has an **ID**, such as `northwind-prod-4481`.

The ID is different from every other project ID in the world, and it can never be changed. Commands and programs use it, so check it before you press a button that deletes something.

## Folders and organizations

A company with many projects can sort them into **folders**. All of them belong to the **organization**, which stands for the company itself.

> **Diagram 2.** Shows: a tree. The organization “Northwind” at the top, a folder “Shop” under it, and two projects under the folder. Highlighted: the path from the top to the production project.

## Keep this one idea

A project is a box around one piece of work. Check which box you are in before you change something.

---

Sources, checked 2026-12-31:

- [Creating and managing projects](https://cloud.google.com/resource-manager/docs/creating-managing-projects): name and ID
- [Resource hierarchy](https://cloud.google.com/resource-manager/docs/cloud-platform-resource-hierarchy): organization, folders, projects
