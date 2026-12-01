---
name: reviewing-documu-docs
description: Documuのpurpose.yml、glossary.yml、ADR、goals、requirementsをschemaの文章guidanceに照らしてレビューする。これらの文書を作成・編集したあと、既存メモを移行するとき、またはユーザーがDocumu文書のレビューを求めたときに使う。
---

# Documu文書のレビュー

`documu check` は構造検証であり、意味的な適合を保証しない。意味の正本はschemaのdescription。

1. `documu schema purpose|glossary|adr|goals|requirements` で対象schemaを読み直し、各フィールドをdescriptionと照合する。チェックリストをここに複写しない — 常にschemaを読む
2. 1ファイルからは判断できない論点(goalsのsufficiency等)はグラフ全体を読んで判断する
3. 「この文書が制約していない振る舞いの次元は何か」を列挙し、意図的な自由か見落としかをユーザーと確認する
4. semantic reviewのあとに `documu check` を実行し、結果を分けて報告する
