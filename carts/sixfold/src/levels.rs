//! Level maps, built by a script from hand-drawn rooms; edit freely.
//! Legend: `#` ground  `B` brick  `=` one-way  `^`/`v` spikes  `o` spring
//!         `*` gem  `S` spawn  `C` checkpoint  `G` goal
//!         `%` crumbling  `<` `>` belts  `~` ice  `:` platform stop
//!         `w` walker  `k` spiky  `f` bat  `t` turret
//!         `+` shield  `@` orb  `&` boots  `!` star  `MMM`/`HHH` moving platforms

use crate::sim::Level;

pub const COUNT: usize = 6;

pub fn load(i: usize) -> Level {
    match i {
        0 => Level::parse("MEADOW", &MEADOW),
        1 => Level::parse("CAVERN", &CAVERN),
        2 => Level::parse("SKYWAY", &SKYWAY),
        3 => Level::parse("FOUNDRY", &FOUNDRY),
        4 => Level::parse("GLACIER", &GLACIER),
        _ => Level::parse("CITADEL", &CITADEL),
    }
}

#[rustfmt::skip]
static MEADOW: [&str; 24] = [
    "",
    "",
    "                                                                              *",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                       *      BB",
    "                                                                              BB",
    "                                                  *                   ===     BB",
    "                                                                              BB",
    "                                                                   ===        BB",
    "                                                                              BB                            C                      *",
    "                                                                ===           BB                          ########                          *",
    "                                                                              BB                          ########",
    "                                                             ===                                        ##########",
    "                                        C    w                                                        & ##########",
    "                                     ####################   #######################                   ############",
    "                 +           ^^      ####################   #######################       ####        ############",
    "   S       w   ######   #################################   ###########################   ####   #################                                          G",
    "#####################   #################################   ###########################   ####   #################                                  ############",
    "#####################   #################################   ###########################   ####   #################          w               o       ############",
    "#####################   #################################   ###########################^^^####^^^###############################################################",
    "#####################   #################################   ####################################################################################################",
];

#[rustfmt::skip]
static CAVERN: [&str; 24] = [
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
    "              BB * BB           vvvvv         BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB                                                            *",
    "              BB   BB                         BBBBBBBBBBBBBBBBBBBBBBBBB   BB* BB",
    "              BB   BB                         BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB                            *",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB                                        f",
    "                                              BBBBBB      *      BBBBBB   BB  BB",
    "                                              BBBBBB             BBBBBB   BB  BB",
    "                                              BBBBBB             BBBBBB   BB  BB",
    "                                                                          BB  BB",
    "                                                                          BB  BB",
    "                                 ^^                        +                                       ####   ####        !                                               G",
    "   S        k               #############  C   w       ^^     ^^                        t C        ####   ####              C     ^^####^^^####^^^              ##########",
    "#########################%%%####################################################################   ####   ####   #########################################################",
    "#########################   ####################################################################   ####   ####   #########################################################",
    "#########################   ####################################################################^^^####^^^####^^^#########################################################",
    "#########################   ##############################################################################################################################################",
];

#[rustfmt::skip]
static SKYWAY: [&str; 30] = [
    "",
    "",
    "                                                                                                                                                                          *",
    "                                                                                                                                                                          BB",
    "                                                                                                                                                                          BB",
    "                                                                                                                                                                          BB",
    "                                                                                                              BBB         BBB                                             BB",
    "                                                                                                              BBB         BBB                                             BB",
    "                                                                                                                                        BBBBBBBBBBBBBBBBBBBBBBBBBBB       BB",
    "                                                                                                                                        BBBBBBBBBBBBBBBBBBBBBBBBBBB       BB",
    "                                                                                                                   *                                *                     BB",
    "                                                                                                                     f           f                                        BB",
    "                                      *                                                                                                                                   BB",
    "                                                     ==================                   *                                                                               BB",
    "                                                                                                                                                                          BB",
    "",
    "                                                               :MMM                               :",
    "                                                                                                                                                                                G",
    "                                                                                                                                                                      ##############",
    "                                               C   o                                                                             C                            #####   ##############",
    "                                   #######   ########                                                                         #######   #####   ####   ####   #####",
    "   S                      ######   #######   ########                                            #####   ####%%%%###   ####   #######   #####   ####   ####",
    "#############   #######   ######                        #####                                C   #####   ####   ####   ####",
    "#############   #######                                 #####   #####   ###########        #####",
    "#############                                                   #####   ###########        #####",
    "#############                                                                         #####",
    "#############                                                                         #####",
    "#############",
    "#############",
    "#############",
];

#[rustfmt::skip]
static FOUNDRY: [&str; 24] = [
    "",
    "",
    "",
    "                                                                              *",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB",
    "                                                                              BB            *",
    "                                                                              BB                                                            *",
    "                              BBBBBBB                  *                      BB",
    "                              BBBBBBB                                         BB",
    "                                 *                     @                      BB",
    "",
    "",
    "",
    "   S        w                         t                            #####################    o   k                t    C       w             &                            G",
    "######################   >>>>>>>>>>>>>>>>>>>>>%%%%%%%%%%%%%%%%%%##################################<<<<<<<<<<<<<<################   %%%%   ######   %%%%    ################",
    "######################   #####################                  ################################################################          ######       ################",
    "######################   #####################                  ################################################################          ######       ################",
    "######################   #####################                  ################################################################          ######       ################",
];

#[rustfmt::skip]
static GLACIER: [&str; 26] = [
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "                                                                          :                                  *                                   BBB",
    "                                                                                 *                           BB                                   *",
    "                                                                             ######                          BB",
    "                                                                             ######                          BB",
    "                                                                                                             BB",
    "                                                                                                             BB      f",
    "                                                  f                                                          BB",
    "                                                                                                             BB                                               *",
    "                                                                                                             BB",
    "                                                                                                             BB                              f                @",
    "                                                                                                             BB",
    "                                                         *                                                   BB",
    "                                                                                                             BB",
    "                                                                                                                                                                  G",
    "   S                                       w                           C  HHH   :    w      :                                          ~~~~~~~~#######    ~~~~~~~~~~~~~",
    "##########~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~  ~~~~~~~~~~~~~~~~~  ~~~~~~##########################~~~~~~~~  ~~~~~~~~  ~~~~~~~~  ~~~~~~~~  ###############    #############",
    "##########################################  #################  ########################################  ########  ########  ########  ###############    #############",
    "################################ #########  #################  ########################################  ########  ########  ########  ###############    #############",
    "################################ #########  #################  ########################################  ########  ########  ########  ###############    #############",
];

#[rustfmt::skip]
static CITADEL: [&str; 24] = [
    "",
    "",
    "",
    "",
    "                                                                       *",
    "                                                                      BBB",
    "                                                                      BBB",
    "                                                                      BBB",
    "                                                                      BBB",
    "                                                                      BBB                          BBBBB",
    "                                                                      BBB                            *",
    "                                                                      BBB",
    "                                                                      BBB                                              :MMM               :",
    "                                                BBB                   BBB          f",
    "                                    BBBBB        *                    BBB",
    "                                     *                                BBB",
    "                                                                      BBB                                           *",
    "",
    "                                                !",
    "   S         w                         t                            C             w              w                                 +                                   G",
    "###################   ########################   %%%%%%%%%%%%%%%%%>>>>>>>>>>>>>>>>>>>>>>>>>#########   #########  %%%%   ####   %%%%   ####   k             ##############",
    "###################   ########################                    ##################################   #########         ####          ####   #######################",
    "###################   ########################                    ##################################   #########         ####          ####   #######################",
    "###################   ########################                    ##################################   #########         ####          ####   #######################",
];
