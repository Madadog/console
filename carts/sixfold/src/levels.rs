//! Level maps. Generated from a small builder script; edit freely.
//! Legend: `#` ground  `B` brick  `=` one-way  `^`/`v` spikes  `o` spring
//!         `*` gem  `S` spawn  `C` checkpoint  `G` goal

use crate::sim::Level;

pub const COUNT: usize = 3;

pub fn load(i: usize) -> Level {
    match i {
        0 => Level::parse("MEADOW", &MEADOW),
        1 => Level::parse("CAVERN", &CAVERN),
        _ => Level::parse("SKYWAY", &SKYWAY),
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
    "                                        C                                                               ##########",
    "                                     ####################   #######################                   ############",
    "                             ^^      ####################   #######################       ####        ############",
    "   S           ######   #################################   ###########################   ####   #################                                          G",
    "#####################   #################################   ###########################   ####   #################                                  ############",
    "#####################   #################################   ###########################   ####   #################                          o       ############",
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
    "                                              BBBBBBBBBBBBBBBBBBBBBBBBB   BB  BB",
    "                                              BBBBBB      *      BBBBBB   BB  BB",
    "                                              BBBBBB             BBBBBB   BB  BB",
    "                                              BBBBBB             BBBBBB   BB  BB",
    "                                                                          BB  BB",
    "                                                                          BB  BB",
    "                                 ^^                                                                ####   ####                                                        G",
    "   S                        #############  C           ^^     ^^                          C        ####   ####              C     ^^####^^^####^^^              ##########",
    "#########################   ####################################################################   ####   ####   #########################################################",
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
    "                                                                                                                                                                          BB",
    "                                      *                                                                                                                                   BB",
    "                                                     ==================                   *                                                                               BB",
    "                                                                                                                                                                          BB",
    "",
    "",
    "                                                                                                                                                                                G",
    "                                                                                                                                                                      ##############",
    "                                               C   o                                                                             C                            #####   ##############",
    "                                   #######   ########                                                                         #######   #####   ####   ####   #####",
    "   S                      ######   #######   ########                                            #####   ####   ####   ####   #######   #####   ####   ####",
    "#############   #######   ######                        #####                                C   #####   ####   ####   ####",
    "#############   #######                                 #####   #####   ###########        #####",
    "#############                                                   #####   ###########        #####",
    "#############                                                                         #####",
    "#############                                                                         #####",
    "#############",
    "#############",
    "#############",
];
