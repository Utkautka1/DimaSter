cask "dimaster" do
  version "2.2.0"

  arch arm: "aarch64", intel: "x86_64"

  sha256 arm:   :no_check,
         intel: :no_check

  url "https://github.com/Utkautka1/DimaSter/releases/download/v#{version}/DimaSter-#{version}-#{arch}.dmg"
  name "DimaSter"
  desc "Fast, native terminal emulator configured in Lua 5.4"
  homepage "https://github.com/Utkautka1/DimaSter"

  depends_on macos: ">= :big_sur"

  app "DimaSter.app"
  binary "#{appdir}/DimaSter.app/Contents/MacOS/dimaster"

  postflight do
    terminfo = "#{appdir}/DimaSter.app/Contents/Resources/dimaster.terminfo"
    if File.exist?(terminfo) && which("tic")
      system_command "/usr/bin/tic", args: ["-x", "-o", "#{ENV["HOME"]}/.terminfo", terminfo]
    end
  end

  zap trash: [
    "~/.config/dimaster",
    "~/.local/share/dimaster",
    "~/Library/Preferences/io.github.Utkautka1.DimaSter.plist",
    "~/Library/Saved Application State/io.github.Utkautka1.DimaSter.savedState",
  ]
end
