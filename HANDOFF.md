# 이어서 만들기 (handoff)

*For whoever goes on with the development, a person or a program: where things are, how a change gets in, and what has already cost us time. In Korean; the code and its comments are in English.*

2027-01-02에 적음. 이 문서와 [`ARCHITECTURE.md`](ARCHITECTURE.md), [`CONTRIBUTING.md`](CONTRIBUTING.md)를 읽으면 코드를 이어 갈 수 있다. 무엇을 어떤 차례로 만들지의 계획은 저장소 밖에 있으니 저장소 주인에게 받는다.

## 무엇인가

**Kopfkino**는 머릿속에 있는 영상을 처음부터 끝까지 이 안에서 만드는 툴이다. 바탕은 영상에 특화된 게임 엔진이고 처음부터 직접 짠다. 엔티티를 만들고, 이름 붙이고, 씬에 놓고, 엔티티와 카메라를 시간에 따라 움직여 찍는다. 소리와 편집까지 같은 곳에서 끝낸다. 브라우저와 데스크톱이 코어 하나를 쓴다.

지켜 온 생각 넷:

1. **엔진에는 블록만 있다.** 엔진은 장면도, "좋음" 같은 이름도 모르고 값만 받는다. 이름과 그 숫자는 `defaults/`의 고칠 수 있는 파일에 있다. 코드에 남는 수는 까닭을 `tests/numbers.txt`에 적는다.
2. **모든 것은 이름 있는 명령이다.** 화면의 단추, 명령 파일, 프로그램이 같은 명령을 쓰고, 다 되돌릴 수 있다.
3. **작품과 시각이 들어가면 그림이 나온다.** 같은 것을 넣으면 어디서나 같은 그림이다.
4. **막는 것은 둘뿐**: 만드는 사람이 고정한 것, 하면 파일이 깨지는 것.

## 처음 준비

```bash
cargo xtask setup
```

빠진 도구와 까는 법을 말해 준다. 판은 `rust-toolchain.toml`, `package.json`, `xtask`에 적혀 있다. 커밋 훅은 `.githooks`에 있고 비밀이 올라가는 것을 막는다. 건너뛰지 않는다.

화면 시험은 크로미움이 있어야 한다. 다른 자리에 있으면 `KINO_CHROMIUM`에 그 경로를 준다. 그래픽카드 없이도 소프트웨어로 그리며, `KINO_GPU=required`면 그리지 못할 때 시험이 건너뛰지 않고 떨어진다.

## 바꾸는 차례

1. 무엇을 할지 짧게 적고, 코드와 바깥을 찾아본 뒤 정한다.
2. 명령은 `crates/kino_commands`의 `define!`에 한 번 적는다. 타입, 도움말, 무작위 시험이 거기서 나온다. 적은 뒤 `cargo xtask api`.
3. 화면에서 눌러 쓸 수 있게 같이 만든다. 지금은 꾸미지 않는다. 모든 단추는 `Do`이고, 꺼진 단추는 까닭을 말한다.
4. 새 시험은 고치기 전의 코드에서 떨어지는 것을 본다.
5. `CHANGELOG.md` 맨 위에 영어 한 줄, 한국어 한 줄. 어디서 해 보면 되는지 적는다.
6. 올리기 전에 모두 돌린다:

```bash
cargo fmt --all && cargo xtask check && typos
```

```bash
cargo nextest run --workspace --no-fail-fast
```

```bash
pnpm exec vitest run
```

화면 시험은 먼저 짓고 돌린다. 화면을 다시 지을 때마다 셋째 것까지 한다.

```bash
cargo xtask wasm && pnpm run build && cargo run -q -p xtask -- sizes
```

```bash
pnpm exec playwright test --trace off --reporter list
```

7. 가지 `try-mac`에 먼저 올린다. 거기서 CI(리눅스, 윈도, 브라우저)와 Mac이 돈다. 둘 다 초록이면 **같은 커밋**을 `main`에 올린다. 그러면 데모가 저절로 새로 올라간다. 강제로 밀지 않는다.

`test/editor-e2e`는 편집기를 밖에서 눌러 보는 시험이다. 따로 이어 가는 일이라 제 [`HANDOFF.md`](test/editor-e2e/HANDOFF.md)와 `NOTES.md`가 그 안에 있다. 그쪽의 커밋이 `main`에 바로 들어오니 올리기 전에 합친다. `known(번호)`가 앞에 있는 것은 아직 안 고친 이슈다. 고쳤으면 그 줄을 지운다.

## 이미 배운 것

- **시험이 가끔 빨가면 대개 진짜 고장이다.** "느린 기계 탓"이라고 하기 전에 혼자 여러 번 돌리고, 앞 기록의 시간과 견준다. 모두 초록이어도 전보다 느려졌는지 본다.
- 그림을 견주는 화면 시험은 `apps/web/tests/help/still.ts`를 쓴다. 그 위에 겹친 것을 가리고, 그림이 멈출 때까지 기다린다. 나중에 받는 조각이 늦게 오면 겹친 칸의 크기가 바뀐다.
- 크기의 한도는 GitHub에서 1 KB쯤 더 나올 수 있다. 한도에 딱 맞추지 않는다.
- 검사 결과를 `tail` 같은 것에 이으면 빨간 것이 가려진다. `&&`로 잇는다.
- 폴더(worktree)를 바꿔 가며 같은 `target`을 쓰면 옛것이 남는다. 소스를 모두 `touch`한다.
- 시험이 도는 동안 그 폴더에서 화면을 다시 짓지 않는다.
- 그림을 견주는 시험은 `--look draft`라고 적는다. 안 적으면 그래픽카드가 있을 때와 없을 때가 다르다.
- 기준 그림은 `cargo xtask test --accept`로 바꾸되, 왜 달라졌는지 먼저 밝힌다.
- 나온 적 있는 파일 형식(`crates/kino_document/src/old`, `tests/projects/format-*`)은 고치지 않는다. 바꾸려면 번호를 올리고 옛것에서 올라오는 단계를 쓴다.
- 여러 번 만드는 큰 GPU 자원은 브라우저에서 직접 `.destroy()`한다. 안 그러면 탭이 죽는다.
- WGSL에서 `from` 같은 말은 쓸 수 없고, 자리 옮김(`<<`)에는 괄호가 있어야 한다.
- 화면에서 기다렸다가 이어지는 일은 누른 순간이 아니라 가장 새 상태를 봐야 한다(`useSteady`). 숫자를 두 번 빠르게 치면 앞의 것을 잃던 고장이 여기서 나왔다.
- 열린 작품에 딸린 화면의 상태는 다른 작품을 열 때 비운다(`useProject`의 `came`).
- 맨 윗줄은 폭 1280에서 더 넓어지면 줄이 바뀌고 그림이 작아진다.
- 방문자가 첫 그림 전에 받는 양에는 한도가 있다(`xtask/src/sizes.rs`).

## 지금 어디까지

되는 것은 모두 [`CHANGELOG.md`](CHANGELOG.md)에 날짜대로 있다. 맨 위가 가장 새것이고, 어디서 해 보면 되는지도 적혀 있다.

마지막으로 한 일은 씬의 부분을 영화에 넣는 것이다: 사이에 넣기(W), 덮어쓰기(D), 샷 바꾸기(Shift+R), 맨 뒤에 붙이기(E). 명령은 `crates/kino_commands/src/commands/insert.rs`, 화면은 `packages/editor/src/timeline/Into.tsx`. 남은 것: 거꾸로 가는 부분은 명령으로만 고를 수 있다.

**하다 만 것 하나**: 가지 `names-for-files`. 파일 이름의 틀(`{scene:3}-{shot:4}`)을 읽어 모든 운영체제에서 쓸 수 있는 이름을 만드는 `crates/kino_commands/src/naming.rs`까지 있고, 아직 아무 데서도 쓰지 않는다. 이어서 할 것:

- 작품이 제 틀을 갖게 하고(형식 번호가 오른다), 처음 틀은 `defaults/work.json`에 둔다.
- 내보내기, `kino`, 미리 보기가 같은 물음 하나로 이름을 얻는다. 겹치면 뽑기 전에 말한다. 작품에 영화가 둘 이상이면 영화 이름이 들어간다.
- 샷마다 한 파일로 내보내기. 그림의 번호는 샷 안에서 세어, 샷의 차례를 바꿔도 이름이 그대로다.
- 여럿의 이름을 한꺼번에 바꾸는 명령과, 바뀔 이름을 먼저 보여 주는 물음.
- `kino`는 있는 파일을 `--overwrite` 없이 덮어쓰지 않는다.

## 이슈

누가 올렸든 똑같이 본다. 직접 다시 해 보고, 만들지 말지 정하면 까닭을 적고 닫는다. 겹치면 앞의 이슈를, 고쳤으면 커밋을 단다. 열어 두는 것은 아직 못 정한 것뿐이다. 작품을 잃거나 깨지는 것이 먼저, 그다음 코어의 버그, 새 기능은 그 뒤다.
