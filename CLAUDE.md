# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 현재 상태

기술 스택은 정해졌지만 앱 코드는 아직 없다. 있는 것은 `designs/`의 디자인 시안뿐이다. Cargo 프로젝트를 만들면 이 파일에 빌드·린트·테스트 명령(단일 테스트 실행 포함)을 추가하고 이 절을 지운다.

## 기술 스택과 배포

- 화면까지 전부 Rust로 만든다. React나 별도의 JS 프론트엔드를 두지 않는다.
- Leptos를 클라이언트 렌더링(CSR)으로 쓰고 Trunk로 빌드해 GitHub Pages에 배포한다. Pages는 정적 파일만 제공하므로 SSR과 서버 함수는 쓸 수 없다.
- 프로젝트 저장소로 배포하면 주소가 `/<저장소 이름>/` 아래에 놓이므로 Trunk의 `--public-url`을 그 경로로 맞춘다.

## 만들 것

한국어 명언 웹사이트. 사용자가 고른 기능은 네 가지다.

- 랜덤 명언
- 오늘의 명언: 하루 동안 같은 명언을 유지
- 즐겨찾기: 기기에 저장
- 복사·공유

## 디자인 시안

`designs/index.html`을 브라우저로 열면 시안 다섯 개를 비교할 수 있다. 빌드 없이 `file://`로 동작하고 실제 API를 호출한다. 어느 시안으로 구현할지는 아직 정해지지 않았다.

- 동작은 모두 `designs/shared/quotes.js`에 있다. `Saegim.card`(명언 한 자리)와 `Saegim.list`(저장 목록)가 `data-*` 속성으로 각 시안의 마크업에 붙고, 시안별 조판은 `onPaint` 콜백과 각 `index.html`의 인라인 스크립트가 맡는다. 이 파일은 시안용이라 앱에 그대로 싣지 않고 Rust로 옮긴다. 옮길 때 기준이 되는 동작(오늘의 명언 보관, 연속 중복 회피, 늦은 응답 무시, 되돌리기, 자정 처리)이 여기 있다.
- `localStorage` 키 `saegim.today`, `saegim.saved`를 다섯 시안이 함께 쓴다.
- 주소에 `?demo=saved|empty|error|loading`을 붙이면 저장소를 건드리지 않고 그 상태를 볼 수 있다.
- 색·글꼴·크기는 각 시안의 `tokens.css`에만 선언한다. `style.css` 첫머리의 Hallmark 주석은 hallmark 스킬의 검사 도구가 읽으므로 지우지 않는다.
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
