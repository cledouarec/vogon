# Examples

Two workspaces that show every feature of Vogon:

- [`corporate`](corporate): the reference processes of a company, a software
  development process in four phases, with its roles, work products and
  guidance.
- [`project-x`](project-x): a project that depends on `corporate` and tailors
  its process: it removes the security audit, adds a threat model, replaces
  the implementation step with test-driven development and rewires the links
  that pointed to the removed elements.

Check them and generate their documentation:

```sh
vogon check -c examples/corporate/vogon.yaml
vogon build -c examples/project-x/vogon.yaml --output target/project-x-docs
```
