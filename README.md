# 새김

지금 시각의 빛이 드는 벽에 한국어 명언 한 문장을 보여 주는 웹사이트입니다.

**[yeongkyo1997.github.io/saegim](https://yeongkyo1997.github.io/saegim/)**

[![창으로 든 햇빛이 비치는 벽에 명언 한 문장이 걸린 화면](designs/shots/4-changbit.jpg)](https://yeongkyo1997.github.io/saegim/)

_구현의 바탕이 된 시안 화면입니다._

## 기능

- **다른 문장 보기**: 명언을 무작위로 하나 불러옵니다.
- **오늘의 명언**: 하루 동안 같은 명언을 보여 줍니다. 명언은 기기마다 다릅니다.
- **저장**: 마음에 드는 문장을 브라우저에 모아 둡니다. 지운 직후에는 되돌릴 수 있습니다.
- **복사와 공유**: 문장을 글로 복사하거나, 1080×1080 이미지 카드로 저장하고 공유합니다.
- **시각에 따른 빛**: 창빛의 기울기와 색이 기기 시각에 따라 바뀝니다. 낮에는 햇빛, 밤에는 달빛이 듭니다.
- **배경음악**: "음악 켜기"를 누를 때만 음원을 내려받아 재생합니다.

이미지 공유와 이미지 복사 버튼은 해당 기능을 지원하는 브라우저에서만 보입니다.

## 로컬에서 실행하기

Rust stable과 [Trunk](https://trunkrs.dev/) 0.22.3이 필요합니다.

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.3 --locked

git clone https://github.com/yeongkyo1997/saegim.git
cd saegim
trunk serve
```

브라우저에서 <http://127.0.0.1:8080>을 엽니다. 명언은 외부 API에서 받아 오므로 인터넷 연결이 필요합니다.

## 검사와 테스트

테스트는 브라우저 없이 실행됩니다.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test
```

## 구조

화면까지 Rust로 작성한 [Leptos](https://leptos.dev/) 클라이언트 렌더링 앱입니다. 서버는 없습니다.

| 경로 | 역할 |
| --- | --- |
| `src/app.rs` | 화면 컴포넌트 |
| `src/wall.rs` | 벽에 걸린 명언의 상태. 늦게 온 응답을 버립니다. |
| `src/quote.rs` | 명언 타입 |
| `src/saved.rs` | 저장 목록과 되돌리기 |
| `src/light.rs`, `src/light.frag` | 시각에 따른 빛 계산과 WebGL 그리기 |
| `src/card.rs` | 공유용 이미지 카드 |
| `src/browser.rs` | 저장소, 네트워크, 클립보드 등 브라우저 API |
| `styles/` | CSS. 색, 글꼴, 크기는 `tokens.css`에 있습니다. |
| `designs/` | 처음에 만든 시안 다섯 개. `designs/index.html`에서 비교할 수 있습니다. |

## 배포

`main`에 push하면 [GitHub Actions](.github/workflows/pages.yml)가 검사와 테스트를 거쳐 GitHub Pages에 배포합니다.

포크해서 배포하려면 저장소 설정의 Pages 소스를 **GitHub Actions**로 바꿉니다. 주소의 하위 경로는 저장소 이름에 맞춰 자동으로 정해집니다. 배포 빌드를 직접 만들 때는 경로를 지정합니다.

```sh
trunk build --release --public-url /saegim/
```

## 출처

- 명언: [korean-advice-open-api](https://github.com/gwongibeom/korean-advice-open-api) (MIT). 개인이 운영하는 서비스라 중단되면 새 명언을 불러올 수 없습니다.
- 배경음악: ACE Music V1 Flash로 생성했습니다.
- 글꼴: [Gothic A1](https://fonts.google.com/specimen/Gothic+A1)
