---
name: creating-documu-docs
description: Documuのpurpose.yml、glossary.yml、ADR、goals、requirementsを新規作成・追記するときに使う。プロジェクトへのdocumu導入、ADRの起草、glossaryへのterm追加、goalやrequirementの作成で、調査とユーザーへの質問を経て文書を作成する。
---

# Documu文書の作成

`documu schema purpose|glossary|adr|goals|requirements` で対象schemaを読む。descriptionが正本であり、ルールをここに複写しない — 複写は腐る。

共通: 調査で分かることをユーザーに質問しない。ユーザーにしか分からないことを推測で書かない。列挙可能な空間(選択肢、既存アプローチ)は全数を列挙する。作成後はreviewing-documu-docsでsemantic reviewしてから `documu check` する。

## purpose / ADR / glossary(調査駆動)

材料は外部にある。一次ソース(公式ドキュメント、仕様、リポジトリ)を読み、既存コードやコミット履歴も材料にする。

- purpose.yml: 類似ツールと既存アプローチ — existing_limitsを実在のもので埋めるため
- ADR: 各alternativeの実態と採用事例。書く前に各選択肢の最強の根拠を説明できなければ調査に戻る。多数派や第一印象で書かない
- glossary.yml: 用語の一般的な意味とproject固有意義のズレ

## goals / requirements(意図の引き出し駆動)

材料はユーザーの頭の中にある。質問の質が成果を決める。

1. 既存の `<docs_dir>/goals` と `<docs_dir>/requirements` を読んでから質問する。聞かなくて済むことを聞かない
2. 「なぜ必要か」「どうなっていたら達成か」でstatementを育てる。ユーザーの最初の表現はたいていタスクか手段なのでそのまま採用しない
3. **下書きの段階で「この文書が制約していない振る舞いの次元は何か」を列挙し、ピン留めか意図的な自由かをユーザーに選ばせる**。沈黙は「考えた上の自由」と「思いつかなかった」を区別できず、仕様の漏れの最大の発生源
4. requirementsはfit_criterionの具体例をその場で書いてみる。書けなければstatementがまだ観測可能でない証拠なので2に戻る

## 調査yml

`tmp/research/<date>-<slug>.yml` に書ける(schema未定義、check対象外、コミットしないローカルメモ)。重要な事実は文書本体に写して自己完結させる — 調査ymlは証跡であり正本ではない。更新せず、調べ直しは新ファイルにする。

```yaml
topic: 調査の対象
date: "2026-11-30"
purpose: 何のために調べたか
questions:
  - 調査時点の問い
findings:
  - subject: 調べた対象
    summary: 分かったこと
    sources:
      - https://example.com
conclusion: 調査の結論
feeds: どの文書・判断の入力になったか
```
