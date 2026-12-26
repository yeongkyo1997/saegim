# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 명령

Rust stable에 `wasm32-unknown-unknown` 타깃과 Trunk 0.22.3이 필요하다.

```sh
trunk serve                                   # 개발 서버, http://127.0.0.1:8080
trunk build --release --public-url /saegim/   # 배포 빌드, 결과는 dist/
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test                                    # 전체 테스트, 브라우저 없이 실행된다
cargo test wall::tests::picking_cancels_the_pending_request -- --exact   # 테스트 하나
```

## 구조

Leptos 0.8 CSR 앱이다. 규칙은 웹 타입이 없는 모듈에 두고 네이티브 테스트로 확인한다.

- `src/quote.rs`: 명언 타입. 작성자나 문장이 비면 역직렬화가 실패한다. 동일성은 작성자와 문장이다.
- `src/wall.rs`: 벽에 걸린 명언 한 자리의 상태 기계. 요청마다 `Ticket`을 발급해 늦은 응답을 버린다.
- `src/saved.rs`: 저장 목록(최신순)과 되돌리기.
- `src/light.rs`, `src/light.frag`: 시각에 따른 빛 계산과 WebGL 그리기. WebGL이 없어도 화면은 동작한다.
- `src/card.rs`: 공유용 정사각 이미지. 줄바꿈과 글자 크기 계산, 캔버스 그리기. 빛은 벽의 WebGL 캔버스를 잠깐 빌려 그린다.
- `src/browser.rs`: `localStorage`, `fetch`, 클립보드, 공유, 파일 저장, 시계를 만지는 유일한 모듈.
- `src/app.rs`: Leptos 컴포넌트.

CSS는 `styles/`의 세 파일이다. Trunk가 `@import`를 따라가지 않으므로 `index.html`에서 각각 링크한다. 색·글꼴·크기는 `styles/tokens.css`에만 선언하고, `styles/style.css` 첫머리의 Hallmark 주석은 hallmark 스킬의 검사 도구가 읽으므로 지우지 않는다.

## 기술 스택과 배포

- 화면까지 전부 Rust로 만든다. React나 별도의 JS 프론트엔드를 두지 않는다.
- Leptos를 클라이언트 렌더링(CSR)으로 쓰고 Trunk로 빌드해 GitHub Pages에 배포한다. Pages는 정적 파일만 제공하므로 SSR과 서버 함수는 쓸 수 없다.
- `main`에 push하면 `.github/workflows/pages.yml`이 검사와 테스트를 거쳐 배포한다. 저장소 설정의 Pages 소스는 GitHub Actions여야 한다.
- 프로젝트 저장소로 배포하면 주소가 `/<저장소 이름>/` 아래에 놓이므로 Trunk의 `--public-url`을 그 경로로 맞춘다.

## 만들 것

한국어 명언 웹사이트. 사용자가 고른 기능은 네 가지다.

- 랜덤 명언
- 오늘의 명언: 하루 동안 같은 명언을 유지
- 즐겨찾기: 기기에 저장
- 복사·공유: 공유는 창에서 이미지 카드(1080×1080)나 글로 보낸다

배경음악은 그 뒤에 더한 기능이다. 음원은 `assets/window-light.mp3`이고 ACE Music V1 Flash로 만들었다. 브라우저가 자동 재생을 막으므로 "음악 켜기"를 눌러야 내려받아 재생한다.

## 디자인

시안 4(창빛, `designs/4-changbit/`)로 구현했다. `designs/index.html`을 브라우저로 열면 시안 다섯 개를 비교할 수 있다.

- 시안의 동작은 `designs/shared/quotes.js`에 있고, 앱은 이를 Rust로 옮긴 것이다. 시안 파일은 앱에 싣지 않는다.
- 앱과 시안은 `localStorage` 키 `saegim.today`, `saegim.saved`와 JSON 모양이 같다.
- 시안 주소에 붙이는 `?demo=`는 앱에 없다.
- "새김"은 폴더 이름에서 따온 가칭이다.

## 명언 API

`GET https://korean-advice-open-api.vercel.app/api/advice` ([저장소](https://github.com/gwongibeom/korean-advice-open-api), MIT)

```json
{ "author": "안창호", "authorProfile": "한국 독립운동가, 교육자", "message": "..." }
```

- API 키가 필요 없고 CORS가 `*`라서 브라우저에서 직접 호출할 수 있다.
- 호출마다 약 140개 중 하나를 무작위로 준다. 파라미터가 없어 특정 명언이나 날짜별 명언을 요청할 수 없으므로, 오늘의 명언은 클라이언트가 받은 값을 날짜와 함께 보관해야 한다.
- 응답에 `id`가 없다. 즐겨찾기의 중복 판별은 `author`와 `message`로 하고, 명언 내용 전체를 저장해야 한다.
- 직전과 같은 명언이 연속으로 나올 수 있다.
- 개인이 운영하는 서비스라 중단될 수 있으므로 호출 실패 상태를 처리해야 한다.
