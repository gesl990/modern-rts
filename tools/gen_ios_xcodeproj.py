#!/usr/bin/env python3
"""Deterministically generate ios/IronFrontier.xcodeproj for CI/local macOS builds.

Links prebuilt static library target/aarch64-apple-ios/release/libmodern_rts.a into the
IronFrontier app target. Produces an Xcode project that builds with CODE_SIGNING_ALLOWED=NO.
"""
import json
import os
import shutil
import subprocess

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
IOS = os.path.join(ROOT, "ios")
APP_DIR = os.path.join(IOS, "IronFrontier")
PROJ_DIR = os.path.join(IOS, "IronFrontier.xcodeproj")
os.makedirs(PROJ_DIR, exist_ok=True)

# Generate AppIcon.appiconset from the procedural 1024x1024 brand icon.
icon_src = os.path.join(ROOT, "assets", "brand", "app_icon.png")
iconset = os.path.join(APP_DIR, "Assets.xcassets", "AppIcon.appiconset")
os.makedirs(iconset, exist_ok=True)
sizes = [20, 29, 40, 58, 60, 76, 80, 87, 120, 152, 167, 180, 1024]
for s in sorted(set(sizes)):
    out = os.path.join(iconset, f"icon_{s}.png")
    if shutil.which("sips"):
        subprocess.run(["sips", "-z", str(s), str(s), icon_src, "--out", out],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

ios_specs = [
    ("20x20", "2x", 40, "iphone"), ("20x20", "3x", 60, "iphone"),
    ("29x29", "2x", 58, "iphone"), ("29x29", "3x", 87, "iphone"),
    ("40x40", "2x", 80, "iphone"), ("40x40", "3x", 120, "iphone"),
    ("60x60", "2x", 120, "iphone"), ("60x60", "3x", 180, "iphone"),
    ("20x20", "1x", 20, "ipad"), ("20x20", "2x", 40, "ipad"),
    ("29x29", "1x", 29, "ipad"), ("29x29", "2x", 58, "ipad"),
    ("40x40", "1x", 40, "ipad"), ("40x40", "2x", 80, "ipad"),
    ("76x76", "1x", 76, "ipad"), ("76x76", "2x", 152, "ipad"),
    ("83.5x83.5", "2x", 167, "ipad"),
]
imgs = [{"filename": f"icon_{px}.png", "idiom": idiom, "scale": scale, "size": size}
        for size, scale, px, idiom in ios_specs]
imgs.append({"filename": "icon_1024.png", "idiom": "ios-marketing", "scale": "1x", "size": "1024x1024"})
with open(os.path.join(iconset, "Contents.json"), "w", encoding="utf-8") as f:
    json.dump({"images": imgs, "info": {"author": "xcode", "version": 1}}, f, indent=2)
with open(os.path.join(APP_DIR, "Assets.xcassets", "Contents.json"), "w", encoding="utf-8") as f:
    json.dump({"info": {"author": "xcode", "version": 1}}, f)

LDFLAGS = '''(
					"-ObjC",
					"-lmodern_rts",
					"-framework", "UIKit",
					"-framework", "Foundation",
					"-framework", "Metal",
					"-framework", "QuartzCore",
					"-framework", "CoreGraphics",
					"-framework", "CoreText",
					"-framework", "AVFoundation",
					"-framework", "AudioToolbox",
					"-framework", "CoreAudio",
					"-framework", "GameController",
					"-framework", "UniformTypeIdentifiers",
					"-framework", "Security",
					"-framework", "SystemConfiguration",
					"-lc++",
				)'''


def target_cfg(cfg_name, extra):
    return f'''\t\t\tbuildSettings = {{
\t\t\t\tASSETCATALOG_COMPILER_APPICON_NAME = AppIcon;
\t\t\t\tCODE_SIGN_IDENTITY = "";
\t\t\t\tCODE_SIGNING_ALLOWED = NO;
\t\t\t\tCODE_SIGNING_REQUIRED = NO;
\t\t\t\tDEVELOPMENT_TEAM = "";
\t\t\t\tINFOPLIST_FILE = IronFrontier/Info.plist;
\t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = 15.0;
\t\t\t\tLD_RUNPATH_SEARCH_PATHS = (
\t\t\t\t\t"$(inherited)",
\t\t\t\t\t"@executable_path/Frameworks",
\t\t\t\t);
\t\t\t\tLIBRARY_SEARCH_PATHS = (
\t\t\t\t\t"$(inherited)",
\t\t\t\t\t"$(SRCROOT)/../target/aarch64-apple-ios/release",
\t\t\t\t);
\t\t\t\tMARKETING_VERSION = 0.3.0;
\t\t\t\tOTHER_LDFLAGS = {LDFLAGS};
\t\t\t\tPRODUCT_BUNDLE_IDENTIFIER = org.ironfrontier.game;
\t\t\t\tPRODUCT_NAME = "$(TARGET_NAME)";
\t\t\t\tTARGETED_DEVICE_FAMILY = "1,2";
\t\t\t{extra}\t\t\t}};
\t\t\tname = {cfg_name};'''

target_cfg_debug = target_cfg("Debug", "")
target_cfg_release = target_cfg("Release", "\t\t\t\tVALIDATE_PRODUCT = YES;\n")

pbxproj = f'''// !$*UTF8*$!
{{
	archiveVersion = 1;
	classes = {{
	}};
	objectVersion = 56;
	objects = {{

/* Begin PBXBuildFile section */
		AA0000000000000000000011 /* main.m in Sources */ = {{isa = PBXBuildFile; fileRef = BB0000000000000000000011 /* main.m */; }};
		AA0000000000000000000012 /* Assets.xcassets in Resources */ = {{isa = PBXBuildFile; fileRef = BB0000000000000000000012 /* Assets.xcassets */; }};
/* End PBXBuildFile section */

/* Begin PBXFileReference section */
		BB0000000000000000000010 /* IronFrontier.app */ = {{isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = IronFrontier.app; sourceTree = BUILT_PRODUCTS_DIR; }};
		BB0000000000000000000011 /* main.m */ = {{isa = PBXFileReference; lastKnownFileType = sourcecode.c.objc; path = main.m; sourceTree = "<group>"; }};
		BB0000000000000000000012 /* Assets.xcassets */ = {{isa = PBXFileReference; lastKnownFileType = folder.assetcatalog; path = Assets.xcassets; sourceTree = "<group>"; }};
		BB0000000000000000000013 /* Info.plist */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; }};
/* End PBXFileReference section */

/* Begin PBXFrameworksBuildPhase section */
		CC0000000000000000000010 /* Frameworks */ = {{
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		DD0000000000000000000010 = {{
			isa = PBXGroup;
			children = (
				DD0000000000000000000011 /* IronFrontier */,
				DD0000000000000000000012 /* Products */,
			);
			sourceTree = "<group>";
		}};
		DD0000000000000000000011 /* IronFrontier */ = {{
			isa = PBXGroup;
			children = (
				BB0000000000000000000011 /* main.m */,
				BB0000000000000000000012 /* Assets.xcassets */,
				BB0000000000000000000013 /* Info.plist */,
			);
			path = IronFrontier;
			sourceTree = "<group>";
		}};
		DD0000000000000000000012 /* Products */ = {{
			isa = PBXGroup;
			children = (
				BB0000000000000000000010 /* IronFrontier.app */,
			);
			name = Products;
			sourceTree = "<group>";
		}};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		EE0000000000000000000010 /* IronFrontier */ = {{
			isa = PBXNativeTarget;
			buildConfigurationList = FF0000000000000000000010 /* Build configuration list for PBXNativeTarget "IronFrontier" */;
			buildPhases = (
				990000000000000000000011 /* Sources */,
				990000000000000000000012 /* Frameworks */,
				990000000000000000000013 /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
			);
			name = IronFrontier;
			productName = IronFrontier;
			productReference = BB0000000000000000000010 /* IronFrontier.app */;
			productType = "com.apple.product-type.application";
		}};
/* End PBXNativeTarget section */

/* Begin PBXProject section */
		110000000000000000000010 /* Project object */ = {{
			isa = PBXProject;
			attributes = {{
				BuildIndependentTargetsInParallel = 1;
				LastUpgradeCheck = 1510;
				TargetAttributes = {{
					EE0000000000000000000010 = {{
						CreatedOnToolsVersion = 15.1;
					}};
				}};
			}};
			buildConfigurationList = FF0000000000000000000020 /* Build configuration list for PBXProject "IronFrontier" */;
			compatibilityVersion = "Xcode 14.0";
			developmentRegion = en;
			hasScannedForEncodings = 0;
			knownRegions = (
				en,
				Base,
				zh_CN,
			);
			mainGroup = DD0000000000000000000010;
			productRefGroup = DD0000000000000000000012 /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				EE0000000000000000000010 /* IronFrontier */,
			);
		}};
/* End PBXProject section */

/* Begin PBXResourcesBuildPhase section */
		990000000000000000000013 /* Resources */ = {{
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
				AA0000000000000000000012 /* Assets.xcassets in Resources */,
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXResourcesBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		990000000000000000000011 /* Sources */ = {{
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
				AA0000000000000000000011 /* main.m in Sources */,
			);
			runOnlyForDeploymentPostprocessing = 0;
		}};
/* End PBXSourcesBuildPhase section */

/* Begin XCBuildConfiguration section */
		220000000000000000000011 /* Debug */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
				ALWAYS_SEARCH_USER_PATHS = NO;
				CLANG_ENABLE_MODULES = YES;
				COPY_PHASE_STRIP = NO;
				DEBUG_INFORMATION_FORMAT = dwarf;
				ENABLE_TESTABILITY = YES;
				GCC_DYNAMIC_NO_PIC = NO;
				GCC_OPTIMIZATION_LEVEL = 0;
				IPHONEOS_DEPLOYMENT_TARGET = 15.0;
				MTL_ENABLE_DEBUG_INFO = INCLUDE_SOURCE;
				ONLY_ACTIVE_ARCH = YES;
				SDKROOT = iphoneos;
			}};
			name = Debug;
		}};
		220000000000000000000012 /* Release */ = {{
			isa = XCBuildConfiguration;
			buildSettings = {{
				ALWAYS_SEARCH_USER_PATHS = NO;
				CLANG_ENABLE_MODULES = YES;
				COPY_PHASE_STRIP = NO;
				DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym";
				ENABLE_NS_ASSERTIONS = NO;
				IPHONEOS_DEPLOYMENT_TARGET = 15.0;
				MTL_ENABLE_DEBUG_INFO = NO;
				SDKROOT = iphoneos;
				VALIDATE_PRODUCT = YES;
			}};
			name = Release;
		}};
		220000000000000000000021 /* Debug */ = {{
			isa = XCBuildConfiguration;
{target_cfg_debug}
		}};
		220000000000000000000022 /* Release */ = {{
			isa = XCBuildConfiguration;
{target_cfg_release}
		}};
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		FF0000000000000000000010 /* Build configuration list for PBXNativeTarget "IronFrontier" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				220000000000000000000021 /* Debug */,
				220000000000000000000022 /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
		FF0000000000000000000020 /* Build configuration list for PBXProject "IronFrontier" */ = {{
			isa = XCConfigurationList;
			buildConfigurations = (
				220000000000000000000011 /* Debug */,
				220000000000000000000012 /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		}};
/* End XCConfigurationList section */
	}};
	rootObject = 110000000000000000000010 /* Project object */;
}}
'''

with open(os.path.join(PROJ_DIR, "project.pbxproj"), "w", encoding="utf-8") as f:
    f.write(pbxproj)

scheme_dir = os.path.join(PROJ_DIR, "xcshareddata", "xcschemes")
os.makedirs(scheme_dir, exist_ok=True)
scheme = '''<?xml version="1.0" encoding="UTF-8"?>
<Scheme LastUpgradeVersion = "1510" version = "1.7">
   <BuildAction parallelizeBuildables = "YES" buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry buildForTesting = "YES" buildForRunning = "YES" buildForProfiling = "YES" buildForArchiving = "YES" buildForAnalyzing = "YES">
            <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "EE0000000000000000000010" BuildableName = "IronFrontier.app" BlueprintName = "IronFrontier" ReferencedContainer = "container:IronFrontier.xcodeproj"/>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <LaunchAction buildConfiguration = "Release" selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB" launchStyle = "0" useCustomWorkingDirectory = "NO" ignoresPersistentStateOnLaunch = "NO" debugDocumentVersioning = "YES" debugServiceExtension = "internal" allowLocationSimulation = "YES">
      <BuildableProductRunnable runnableDebuggingMode = "0">
         <BuildableReference BuildableIdentifier = "primary" BlueprintIdentifier = "EE0000000000000000000010" BuildableName = "IronFrontier.app" BlueprintName = "IronFrontier" ReferencedContainer = "container:IronFrontier.xcodeproj"/>
      </BuildableProductRunnable>
   </LaunchAction>
   <ArchiveAction buildConfiguration = "Release" revealArchiveInOrganizer = "YES"/>
</Scheme>
'''
with open(os.path.join(scheme_dir, "IronFrontier.xcscheme"), "w", encoding="utf-8") as f:
    f.write(scheme)

print("Generated", os.path.join(PROJ_DIR, "project.pbxproj"))
