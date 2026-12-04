# AGENTS.md

## 目的

- AIエージェントと人間の認識のズレを防ぐ

## ツール

- Rust / Cargo

## Judgment Boundaries

### NEVER (絶対禁止)

- 機密情報や個人情報をコード、Commit、PRに含めない

### ASK (事前確認必須)

- 破壊的なGit操作、GitHubリポジトリ設定の変更

### ALWAYS (必須行動)

- Commit Message、PR Titleは`<type>: <subject>`形式にする
- Commit Messageはなぜ変えたかを記述する
- PR Titleは何をしたかを記述する
- PRは`.github/pull_request_template.md`に従う
- squashマージのcommit subjectは`(#N)`付きにする。`--subject`を指定する場合はPR番号を自分で含める
- Branch名は`<種類>/<内容>`形式にする（TDDなので`test/<内容>`でテストを書き、そこから`impl/<内容>`を切って実装する）

## Available Skills

- なし
