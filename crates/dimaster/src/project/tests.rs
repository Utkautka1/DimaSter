//! Разбор файлов проекта на образцах из реальных репозиториев.

use std::fs;
use std::path::PathBuf;

use dimaster_config::Project;

use super::makefile::{just_recipes, make_targets};
use super::{commands, source::Source};

// временная папка с файлами; `a/b.txt` создаёт и вложенные папки
fn project_dir(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("dimaster-proj-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (name, text) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().expect("папка")).expect("папка");
        fs::write(path, text).expect("файл");
    }
    root
}

fn found(tag: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root = project_dir(tag, files);
    let result = commands(&root, &Project::default());
    fs::remove_dir_all(root).expect("уборка");
    result
}

fn has(list: &[String], want: &[&str]) {
    for item in want {
        assert!(list.iter().any(|c| c == item), "нет {item} в {list:?}");
    }
}

#[test]
fn makefile_targets_skip_patterns_variables_and_phony() {
    let text = ".PHONY: all test\nCC := gcc\nFOO = a:b\nall: build\nbuild test: deps\n\tcc\n%.o: %.c\n\tcc\n$(OBJ): x\n# c: d\n";
    assert_eq!(make_targets(text), ["all", "build", "test"]);
}

#[test]
fn just_recipes_keep_defaults_and_hide_private_ones() {
    let text = "set shell := [\"bash\", \"-c\"]\nversion := \"1\"\nalias b := build\n\n# doc\nbuild target=\"debug\":\n    cargo build\n\n[private]\nhelper:\n    echo\n\n_hidden:\n    echo\n\n@test *args:\n    cargo test\n";
    assert_eq!(just_recipes(text), ["build", "test"]);
}

#[test]
fn node_manager_follows_package_manager_field_then_lockfile() {
    let scripts = r#"{ "scripts": { "build": "x", "dev": "y", "pretest": "z", "test": "t" } }"#;
    let pnpm = found("pnpm", &[("package.json", scripts), ("pnpm-lock.yaml", "")]);
    assert_eq!(pnpm, ["pnpm run build", "pnpm run dev", "pnpm run test"]);
    let yarn = found("yarn", &[("package.json", scripts), ("yarn.lock", "")]);
    assert_eq!(yarn[0], "yarn build");
    let field = r#"{ "packageManager": "bun@1.1.0", "scripts": { "start": "s" } }"#;
    assert_eq!(found("bun", &[("package.json", field)]), ["bun run start"]);
    assert_eq!(
        found("npm", &[("package.json", scripts)])[0],
        "npm run build"
    );
}

#[test]
fn deno_jsonc_comments_and_composer_scripts() {
    let deno = "{\n  // задачи\n  \"tasks\": { \"dev\": \"deno run -A main.ts\" /* x */ }\n}";
    assert_eq!(found("deno", &[("deno.jsonc", deno)]), ["deno task dev"]);
    let composer = r#"{ "scripts": { "test": "phpunit", "post-install-cmd": "x" } }"#;
    assert_eq!(
        found("composer", &[("composer.json", composer)]),
        ["composer run test"]
    );
}

#[test]
fn cargo_workspace_members_bins_examples_and_aliases() {
    let list = found(
        "cargo",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("crates/app/Cargo.toml", "[package]\nname = \"app\"\n"),
            ("crates/app/src/main.rs", "fn main() {}"),
            ("crates/lib/Cargo.toml", "[package]\nname = \"lib\"\n"),
            ("crates/lib/src/lib.rs", ""),
            (".cargo/config.toml", "[alias]\nxtask = \"run -p xtask\"\n"),
        ],
    );
    has(
        &list,
        &["cargo build --workspace", "cargo run -p app", "cargo xtask"],
    );
    assert!(!list.iter().any(|c| c == "cargo run -p lib"), "{list:?}");
    let package = "[package]\nname = \"p\"\n[[bin]]\nname = \"one\"\n[[bin]]\nname = \"two\"\n";
    let bins = found("bins", &[("Cargo.toml", package), ("examples/demo.rs", "")]);
    has(
        &bins,
        &[
            "cargo run",
            "cargo run --bin one",
            "cargo run --bin two",
            "cargo run --example demo",
        ],
    );
}

#[test]
fn go_main_packages_in_root_and_cmd() {
    let list = found(
        "go",
        &[
            ("go.mod", "module x\n"),
            ("main.go", "package main\n\nfunc main() {}\n"),
            ("cmd/tool/main.go", "package main\n"),
        ],
    );
    has(
        &list,
        &[
            "go build ./...",
            "go run .",
            "go run ./cmd/tool",
            "go mod tidy",
        ],
    );
    let library = found(
        "golib",
        &[("go.mod", "module x\n"), ("x.go", "package x\n")],
    );
    assert!(!library.iter().any(|c| c == "go run ."), "{library:?}");
}

#[test]
fn taskfile_skips_internal_tasks() {
    let text = "version: '3'\ntasks:\n  build:\n    cmds: [go build]\n  lint:ci:\n    cmds: [x]\n  helper:\n    internal: true\n    cmds: [y]\n";
    assert_eq!(
        found("task", &[("Taskfile.yml", text)]),
        ["task build", "task lint:ci"]
    );
}

#[test]
fn pyproject_tasks_of_poe_pdm_poetry_and_hatch() {
    let text = "[tool.poe.tasks]\ntest = \"pytest\"\n[tool.pdm.scripts]\nlint = \"ruff .\"\n[tool.poetry.scripts]\ncli = \"pkg:main\"\n[tool.hatch.envs.default.scripts]\nfmt = \"black .\"\n[tool.hatch.envs.docs.scripts]\nbuild = \"mkdocs build\"\n";
    let list = found("py", &[("pyproject.toml", text)]);
    has(
        &list,
        &[
            "poe test",
            "pdm run lint",
            "poetry run cli",
            "hatch run fmt",
            "hatch run docs:build",
        ],
    );
}

#[test]
fn compose_services_get_their_own_actions() {
    let text = "services:\n  web:\n    image: nginx\n  db:\n    image: postgres\n";
    let list = found("compose", &[("compose.yaml", text)]);
    has(
        &list,
        &[
            "docker compose up -d",
            "docker compose logs -f web",
            "docker compose restart db",
        ],
    );
}

#[test]
fn markers_and_parser_order_come_from_the_config() {
    let list = found(
        "marks",
        &[("pom.xml", "<project/>"), ("go.mod", "module x\n")],
    );
    has(&list, &["mvn test", "go build ./..."]);
    let root = project_dir("order", &[("go.mod", "module x\n"), ("pom.xml", "")]);
    let only = Project {
        parsers: vec!["markers".to_owned()],
        ..Project::default()
    };
    assert_eq!(
        commands(&root, &only),
        ["mvn compile", "mvn test", "mvn package"]
    );
    let source = Source {
        directory: &root,
        project: &only,
    };
    assert!(source.exists("go.mod"));
    fs::remove_dir_all(root).expect("уборка");
}

#[test]
fn this_repository_crate_lists_cargo_commands() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = commands(here, &Project::default());
    assert_eq!(
        list,
        [
            "cargo build",
            "cargo test",
            "cargo run",
            "cargo clippy",
            "cargo fmt"
        ]
    );
}

// язык, файлы в папке, команды, которые обязаны появиться
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a [&'a str]);

const LANGUAGES: &[Case] = &[
    (
        "python",
        &[("manage.py", ""), ("requirements.txt", ""), ("tox.ini", "")],
        &[
            "python manage.py test",
            "pip install -r requirements.txt",
            "tox",
        ],
    ),
    (
        "typescript",
        &[("tsconfig.json", "{}")],
        &["npx tsc --noEmit"],
    ),
    (
        "c",
        &[("main.c", "int main(){}")],
        &["gcc -Wall -Wextra -o main *.c"],
    ),
    (
        "cmake",
        &[("CMakeLists.txt", "")],
        &["cmake --build build", "ctest --test-dir build"],
    ),
    (
        "cpp",
        &[("a.cpp", ""), ("b.cpp", "")],
        &["g++ -Wall -Wextra -std=c++20 -o main *.cpp"],
    ),
    (
        "java",
        &[("pom.xml", ""), ("gradlew", ""), ("A.java", "")],
        &["mvn package", "./gradlew build"],
    ),
    (
        "csharp",
        &[("App.sln", ""), ("App/App.csproj", ""), ("Tool.csproj", "")],
        &["dotnet build App.sln", "dotnet run --project Tool.csproj"],
    ),
    (
        "kotlin",
        &[("build.gradle.kts", ""), ("Main.kt", "")],
        &["gradle build"],
    ),
    (
        "swift",
        &[("Package.swift", ""), ("a.swift", "")],
        &["swift test"],
    ),
    (
        "php",
        &[("artisan", ""), ("phpunit.xml", ""), ("index.php", "")],
        &["php artisan serve", "vendor/bin/phpunit"],
    ),
    (
        "ruby",
        &[
            ("Gemfile", ""),
            ("Rakefile", "task :spec\n"),
            ("bin/rails", ""),
            ("app.rb", ""),
        ],
        &["bundle install", "rake spec", "bin/rails server"],
    ),
    (
        "dart",
        &[("pubspec.yaml", "name: x\nenvironment: {}\n")],
        &["dart pub get", "dart test"],
    ),
    (
        "flutter",
        &[(
            "pubspec.yaml",
            "name: x\ndependencies:\n  flutter:\n    sdk: flutter\n",
        )],
        &["flutter run", "flutter build apk"],
    ),
    (
        "r",
        &[
            ("DESCRIPTION", "Package: x"),
            ("analysis.R", ""),
            ("report.Rmd", ""),
        ],
        &["R CMD check ."],
    ),
    ("scala", &[("build.sbt", "")], &["sbt test"]),
    (
        "lua",
        &[("x-1.0-1.rockspec", ""), ("main.lua", "")],
        &["luarocks make x-1.0-1.rockspec"],
    ),
    (
        "shell",
        &[("deploy.sh", "#!/bin/bash\n")],
        &["bash deploy.sh", "shellcheck *.sh"],
    ),
    (
        "matlab",
        &[("solve.m", "function y = solve(x)\ny = x;\nend\n")],
        &["matlab -batch \"run('solve.m')\"", "octave-cli solve.m"],
    ),
    (
        "objc",
        &[("main.m", "#import <Foundation/Foundation.h>\n")],
        &["clang -fobjc-arc -framework Foundation -o main *.m"],
    ),
    (
        "julia",
        &[("Project.toml", "name = \"X\"\n"), ("run.jl", "")],
        &["julia --project -e 'using Pkg; Pkg.test()'"],
    ),
    ("zig", &[("build.zig", "")], &["zig build run"]),
    (
        "perl",
        &[("Makefile.PL", ""), ("cpanfile", ""), ("tool.pl", "")],
        &["perl Makefile.PL", "cpanm --installdeps ."],
    ),
    (
        "haskell",
        &[("app.cabal", ""), ("stack.yaml", ""), ("Main.hs", "")],
        &["cabal build", "stack test"],
    ),
    (
        "solidity",
        &[
            ("foundry.toml", ""),
            ("hardhat.config.ts", ""),
            ("Token.sol", ""),
        ],
        &["forge test", "npx hardhat compile"],
    ),
    (
        "assembly",
        &[("boot.asm", ""), ("start.s", "")],
        &[
            "nasm -f elf64 boot.asm -o boot.o && ld boot.o -o boot",
            "gcc -o start start.s",
        ],
    ),
    (
        "fortran",
        &[("fpm.toml", ""), ("main.f90", "")],
        &["fpm test"],
    ),
    (
        "sql",
        &[
            ("schema.sql", ""),
            ("alembic.ini", ""),
            ("prisma/schema.prisma", ""),
        ],
        &["alembic upgrade head", "npx prisma studio"],
    ),
    (
        "docker",
        &[("Dockerfile", "FROM scratch")],
        &[
            "docker build -t dimaster-proj-docker-PID .",
            "docker run --rm -it dimaster-proj-docker-PID",
        ],
    ),
    (
        "rust",
        &[
            ("Cargo.toml", "[package]\nname = \"x\"\n"),
            ("src/main.rs", ""),
        ],
        &["cargo run", "cargo clippy"],
    ),
    (
        "go",
        &[("go.mod", "module x\n"), ("main.go", "package main\n")],
        &["go run .", "go test ./..."],
    ),
];

#[test]
fn every_listed_language_gets_its_commands() {
    for (tag, files, want) in LANGUAGES {
        let list = found(tag, files);
        // имя папки проекта входит в команды образа Docker
        let suffix = std::process::id().to_string();
        let want: Vec<String> = want.iter().map(|w| w.replace("PID", &suffix)).collect();
        for command in &want {
            assert!(list.contains(command), "{tag}: нет «{command}» в {list:?}");
        }
    }
}

#[test]
fn awkward_file_names_never_reach_the_shell() {
    let list = found("odd", &[("a b.sh", ""), ("x;rm.sh", ""), ("ok.sh", "")]);
    assert!(list.contains(&"bash ok.sh".to_owned()), "{list:?}");
    assert!(
        list.iter().all(|c| !c.contains(';') && !c.contains("a b")),
        "{list:?}"
    );
}

#[test]
fn loose_files_show_up_only_without_a_project_and_stay_few() {
    let scripts: Vec<(String, &str)> = (0..8)
        .map(|i| (format!("tool{i}.sh"), "#!/bin/bash\n"))
        .collect();
    let files: Vec<(&str, &str)> = scripts.iter().map(|(n, t)| (n.as_str(), *t)).collect();
    let list = found("scripts", &files);
    let bash = list.iter().filter(|c| c.starts_with("bash ")).count();
    assert_eq!(bash, 3, "{list:?}");
    assert_eq!(
        list.iter().filter(|c| *c == "shellcheck *.sh").count(),
        1,
        "{list:?}"
    );
    let mut with_make = files.clone();
    with_make.push(("Makefile", "all:\n\ttrue\n"));
    let list = found("scripts-make", &with_make);
    assert_eq!(list, ["make all"], "{list:?}");
}

#[test]
fn loose_python_and_js_files_are_listed_for_a_bare_folder() {
    let list = found("bare", &[("tool.py", ""), ("run.js", "")]);
    has(&list, &["python tool.py", "node run.js"]);
}
